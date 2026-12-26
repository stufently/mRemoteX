mod together;

use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::Instant;

use mrx_store::{DataFile, FailingDisk, NoProtector, known_hosts_from_json};
use tempfile::TempDir;

use super::*;

const LONG: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_millis(100);

type Disk = Arc<Mutex<FailingDisk>>;

fn open(dir: &Path) -> Result<Opened, OpenError> {
    mrx_store::open(dir, Arc::new(NoProtector))
}

fn hosts(names: &[&str]) -> Vec<HostRecord> {
    let host = |name: &&str| HostRecord {
        host: (*name).to_owned(),
        port: 22,
        key: format!("ssh-ed25519 {name}"),
    };
    names.iter().map(host).collect()
}

fn on_disk(bytes: &[u8]) -> Vec<HostRecord> {
    known_hosts_from_json(bytes).unwrap()
}

fn in_folder(dir: &Path) -> Vec<HostRecord> {
    on_disk(&fs::read(dir.join("known_hosts.json")).unwrap())
}

/// The thread opens the folder when the sender is used or dropped.
fn waiting(dir: &TempDir) -> (Sender<()>, Saver, SaverEnd) {
    let (go_on, wait) = channel();
    let path = dir.path().to_owned();
    let (saver, _, end) = Saver::start(move || {
        let _ = wait.recv();
        open(&path)
    })
    .unwrap();
    (go_on, saver, end)
}

#[test]
fn jobs_keep_their_order() {
    let dir = tempfile::tempdir().unwrap();
    let (go_on, saver, end) = waiting(&dir);
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    // Each list has one more, so the last one is there only if it was the last to be saved.
    let mut answers: Vec<_> = (1..=names.len())
        .map(|count| saver.save(Part::KnownHosts(hosts(&names[..count]))))
        .collect();
    go_on.send(()).unwrap();
    let last = answers.pop().unwrap().blocking_recv();
    assert!(matches!(last, Ok(Ok(_))));
    for mut earlier in answers {
        assert!(matches!(earlier.try_recv(), Ok(Ok(_))), "it was skipped");
    }
    assert_eq!(in_folder(dir.path()), hosts(&names));
    assert!(end.finish(LONG));
}

#[test]
fn the_end_waits_for_what_was_sent() {
    let dir = tempfile::tempdir().unwrap();
    let (go_on, saver, end) = waiting(&dir);
    let first = saver.save(Part::KnownHosts(hosts(&["a"])));
    let second = saver.save(Part::KnownHosts(hosts(&["a", "b"])));
    let disk = thread::spawn(move || {
        sleep(SHORT);
        drop(go_on);
    });
    assert!(end.finish(LONG));
    assert_eq!(in_folder(dir.path()), hosts(&["a", "b"]));
    for answer in [first, second] {
        assert!(matches!(answer.blocking_recv(), Ok(Ok(_))));
    }
    // Nobody hangs who comes too late, and another program can use the folder.
    let late = saver.save(Part::KnownHosts(Vec::new()));
    assert!(late.blocking_recv().is_err());
    assert!(matches!(open(dir.path()), Ok(Opened::Ready(..))));
    disk.join().unwrap();
}

#[test]
fn a_dead_disk_does_not_hold_the_end_forever() {
    let dir = tempfile::tempdir().unwrap();
    let (_go_on, saver, end) = waiting(&dir);
    let start = Instant::now();
    assert!(end.finish(LONG), "there is nothing to wait for");
    assert!(start.elapsed() < LONG / 2);

    let (_go_on_too, saver_too, end) = waiting(&dir);
    let _answer = saver_too.save(Part::KnownHosts(hosts(&["a"])));
    assert!(!end.finish(SHORT));
    drop(saver);
}

#[test]
fn a_dead_thread_is_an_error_for_everybody() {
    let (go_on, wait) = channel::<()>();
    let (saver, opening, end) = Saver::start(move || {
        let _ = wait.recv();
        panic!("a bug in a test");
    })
    .unwrap();
    let before = saver.save(Part::KnownHosts(hosts(&["a"])));
    drop(go_on);
    assert!(opening.blocking_recv().is_err());
    assert!(before.blocking_recv().is_err());
    assert!(end.finish(LONG));
    let after = saver.save(Part::KnownHosts(hosts(&["a"])));
    assert!(after.blocking_recv().is_err());
    let error = KnownHostsFile::save(&saver, &hosts(&["a"])).unwrap_err();
    assert_eq!(error.to_string(), strings::SAVING_BROKE);
}

#[test]
fn a_folder_that_is_not_ready_saves_nothing_and_is_free_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_owned();
    fs::write(path.join("connections.json"), "{ damaged").unwrap();
    let (saver, opening, end) = Saver::start(move || open(&path)).unwrap();
    let job = saver.save(Part::KnownHosts(hosts(&["a"])));
    let reason = opening.blocking_recv().unwrap().err().unwrap();
    let NotReady::Problem(Problem::Damaged { file, .. }) = reason else {
        panic!("another reason");
    };
    assert_eq!(file, DataFile::Connections);
    assert!(job.blocking_recv().is_err());
    assert!(end.finish(LONG));
    assert!(!dir.path().join("known_hosts.json").exists());
    assert!(matches!(open(dir.path()), Ok(Opened::Problem(_))));
}

#[test]
fn an_error_of_the_store_reaches_the_keys() {
    let new_disk = || FailingDisk::new::<String>([]);
    let disk = Disk::new(Mutex::new(new_disk()));
    let (saver, opening, end) = {
        let disk = disk.clone();
        Saver::start(move || mrx_store::open_on(Box::new(disk), Arc::new(NoProtector))).unwrap()
    };
    assert!(opening.blocking_recv().unwrap().is_ok());
    *disk.lock().unwrap() = new_disk().stop_after(0);
    match KnownHostsFile::save(&saver, &hosts(&["a"])) {
        Err(SaveKeysError::Failed(text)) => {
            assert!(
                text.starts_with("known_hosts.json cannot be written"),
                "{text}"
            );
        }
        result => panic!("{result:?}"),
    }
    // It works again.
    *disk.lock().unwrap() = new_disk();
    KnownHostsFile::save(&saver, &hosts(&["b"])).unwrap();
    let read = |disk: &Disk| {
        let disk = disk.lock().unwrap_or_else(PoisonError::into_inner);
        mrx_store::Disk::read(&*disk, "known_hosts.json").unwrap()
    };
    assert_eq!(on_disk(&read(&disk).unwrap()), hosts(&["b"]));

    let theirs = br#"{"version":1,"hosts":[]}"#.to_vec();
    let mut changed = disk.lock().unwrap();
    mrx_store::Disk::write_new(&mut *changed, "known_hosts.json", &theirs).unwrap();
    let new = mrx_store::new_name("known_hosts.json");
    mrx_store::Disk::rename(&mut *changed, &new, "known_hosts.json").unwrap();
    drop(changed);
    let result = KnownHostsFile::save(&saver, &hosts(&["c"]));
    assert!(
        matches!(result, Err(SaveKeysError::ChangedOutside)),
        "{result:?}"
    );
    assert_eq!(read(&disk).unwrap(), theirs);
    assert!(end.finish(LONG));
}

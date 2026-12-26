mod answers;
mod ending;
mod jobs;
mod master;
mod together;

use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use mrx_core::HostRecord;
use mrx_ssh::{KnownHostsFile, SaveKeysError};
use mrx_store::{FailingDisk, NoProtector, OpenError, Opened, known_hosts_from_json};
use tempfile::TempDir;

use super::*;
use crate::strings;
pub use jobs::Jobs;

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
    let started = start(dir.path(), move || {
        let _ = wait.recv();
        open(&path)
    });
    (go_on, started.saver, started.end)
}

fn start(dir: &Path, open: impl FnMut() -> Result<Opened, OpenError> + Send + 'static) -> Started {
    Saver::start(Folder::new(dir.to_owned(), open)).unwrap()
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
    assert_eq!(end.finish(LONG), End::Done);
}

#[test]
fn a_dead_thread_is_an_error_for_everybody() {
    let (go_on, wait) = channel::<()>();
    let dir = tempfile::tempdir().unwrap();
    let Started {
        saver, first, end, ..
    } = start(dir.path(), move || {
        let _ = wait.recv();
        panic!("a bug in a test");
    });
    let before = saver.save(Part::KnownHosts(hosts(&["a"])));
    drop(go_on);
    assert!(first.blocking_recv().is_err());
    assert!(before.blocking_recv().is_err());
    assert_eq!(end.finish(LONG), End::Done);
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
    let Started {
        saver, first, end, ..
    } = start(dir.path(), move || open(&path));
    let job = saver.save(Part::KnownHosts(hosts(&["a"])));
    let found = first.blocking_recv().unwrap().found;
    assert!(matches!(found, Found::Problem(..)));
    assert!(job.blocking_recv().is_err());
    assert_eq!(end.finish(LONG), End::Done);
    assert!(!dir.path().join("known_hosts.json").exists());
    assert!(matches!(open(dir.path()), Ok(Opened::Problem(_))));
}

#[test]
fn an_error_of_the_store_reaches_the_keys() {
    let new_disk = || FailingDisk::new::<String>([]);
    let disk = Disk::new(Mutex::new(new_disk()));
    let Started {
        saver, first, end, ..
    } = {
        let disk = disk.clone();
        let dir = Path::new("not used");
        start(dir, move || {
            mrx_store::open_on(Box::new(disk.clone()), Arc::new(NoProtector))
        })
    };
    let found = first.blocking_recv().unwrap().found;
    assert!(matches!(found, Found::Open(_)));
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
    assert_eq!(end.finish(LONG), End::Done);
}

//! What moves files of somebody else must never lose them.

use super::*;
use mrx_store::{DataFile, connections_to_json};

/// Runs `act` with every stop and every loss, and gives the disk after it to `check`.
fn everywhere<T>(
    before: &FailingDisk,
    open: impl Fn(&Shared) -> T,
    act: impl Fn(T),
    check: impl Fn(FailingDisk, &str),
) {
    let (first, end) = operations(before, &open, &act);
    assert!(end > first);
    for dir_sync_works in [true, false] {
        for stop in first..=end {
            for lost in losses(first, end) {
                let context = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let mut disk = before.clone().stop_after(stop).lose(lost);
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let disk = share(disk);
                act(open(&disk));
                check(look(&disk).after_power_loss(), &context);
                check(FailingDisk::new(look(&disk).files()), &context);
            }
        }
    }
}

fn has(disk: &FailingDisk, content: &[u8]) -> bool {
    disk.files().values().any(|file| file == content)
}

#[test]
fn a_foreign_version_is_never_lost() {
    let steps = steps();
    let before = saved(&[&steps.documents[0], &steps.documents[1]]);
    let mut theirs = Document::default();
    server(&mut theirs, "foreign.example");
    let foreign = connections_to_json(&theirs.tree).unwrap().to_vec();
    // The file changes after the program has read it.
    let open = |disk: &Shared| {
        let store = store(disk);
        let mut disk = disk.lock().unwrap();
        disk.write_new("connections.json", &foreign).unwrap();
        disk.rename("connections.json.new", "connections.json")
            .unwrap();
        disk.sync_dir().unwrap();
        drop(disk);
        store
    };
    let act = |mut store: Box<Store>| {
        if store.keep_mine(DataFile::Connections).is_ok() {
            let _ = store.save(connections(&steps.documents[2]));
        }
    };
    everywhere(&before, open, act, |disk, context| {
        assert!(has(&disk, &foreign), "{context}");
        let read = restart(disk).1;
        if read.tree != theirs.tree {
            steps.which(&read, context);
        }
    });
}

#[test]
fn a_damaged_file_is_never_lost() {
    let steps = steps();
    let mut files = saved(&[&steps.documents[0], &steps.documents[1]]).files();
    let copy = files["connections.json.bak"].clone();
    files.insert("connections.json".to_owned(), b"{ damaged".to_vec());
    let before = FailingDisk::new(files);
    for use_copy in [true, false] {
        let open = |disk: &Shared| recovery(start(disk));
        let act = |recovery: Box<mrx_store::Recovery>| {
            let _ = if use_copy {
                recovery.use_previous_copy()
            } else {
                recovery.set_aside()
            };
        };
        everywhere(&before, open, act, |disk, context| {
            assert!(has(&disk, b"{ damaged"), "{context}");
            assert!(has(&disk, &copy), "{context}");
            // Done, or the same question again.
            match start(&share(disk)) {
                Opened::Ready(_, read, _) if use_copy => {
                    assert_eq!(steps.which(&read, context).0, 0);
                }
                Opened::Ready(_, read, _) => assert!(read.tree.children(None).is_empty()),
                Opened::Problem(_) => {}
                Opened::Locked(_) => panic!("{context}"),
            }
        });
    }
}

#[test]
fn unreadable_passwords_are_never_lost() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let secrets = before.files()["secrets.mrx"].clone();
    let work = || Arc::new(FakeProtector("work"));
    let open = |disk: &Shared| {
        let own: Box<dyn Disk> = Box::new(disk.clone());
        ready(open_on(own, work()).unwrap()).0
    };
    let act = |mut store: Box<Store>| {
        if store.start_new_secrets().is_ok() {
            let _ = store.save(connections(&steps.documents[1]));
        }
    };
    everywhere(&before, open, act, |disk, context| {
        assert!(has(&disk, &secrets), "{context}");
        let opened = open_on(Box::new(disk), work()).unwrap();
        // The new passwords, none, or the old ones that are unreadable here.
        steps.which(&ready(opened).1, context);
    });
}

/// An error in the middle of "keep mine": asking again finishes it.
#[test]
fn keep_mine_works_after_an_error() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let foreign = br#"{"version": 1, "nodes": []}"#;
    let changed = |disk: &Shared| {
        let store = store(disk);
        let mut disk = disk.lock().unwrap();
        disk.write_new("connections.json", foreign).unwrap();
        disk.rename("connections.json.new", "connections.json")
            .unwrap();
        drop(disk);
        store
    };
    let (first, end) = operations(&before, changed, |mut store| {
        store.keep_mine(DataFile::Connections).unwrap();
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = changed(&disk);
        assert!(store.keep_mine(DataFile::Connections).is_err());
        store.keep_mine(DataFile::Connections).unwrap();
        store.save(connections(&steps.documents[1])).unwrap();
        let disk = look(&disk);
        assert!(has(&disk, foreign), "failed {failed}");
        assert!(restart(disk).1 == steps.documents[1], "failed {failed}");
    }
}

/// The same for the passwords of another account.
#[test]
fn new_secrets_work_after_an_error() {
    let steps = steps();
    let before = saved(&[&steps.documents[0], &steps.documents[1]]);
    let open = |disk: &Shared| {
        let own: Box<dyn Disk> = Box::new(disk.clone());
        ready(open_on(own, Arc::new(FakeProtector("work"))).unwrap()).0
    };
    let (first, end) = operations(&before, open, |mut store| {
        store.start_new_secrets().unwrap();
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = open(&disk);
        if store.start_new_secrets().is_err() {
            store.start_new_secrets().unwrap();
        }
        store.save(connections(&steps.documents[2])).unwrap();
        let kept = named(&look(&disk).files(), "secrets.mrx.unreadable-");
        assert_eq!(kept.len(), 2, "failed {failed}");
    }
}

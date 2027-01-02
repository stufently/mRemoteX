//! What moves files of somebody else must never lose them.

use super::losses::{Case, everywhere};
use super::*;
use mrx_store::{DataFile, Problem, connections_to_json};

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
        write_outside(disk, &foreign);
        store
    };
    // Or it goes, and theirs is still waiting for its rename.
    let open_unfinished = |disk: &Shared| {
        let store = store(disk);
        replace_outside(disk, "connections.json.new", &foreign);
        let mut disk = disk.lock().unwrap();
        disk.erase("connections.json").unwrap();
        disk.sync_dir().unwrap();
        store
    };
    let act = |mut store: Box<Store>| {
        if store.keep_mine(DataFile::Connections).is_ok() {
            let _ = store.save(connections(&steps.documents[2]));
        }
    };
    let check = |disk: FailingDisk, case: &Case| {
        let context = &case.text;
        assert!(has(&disk, &foreign), "{context}");
        let read = restart(disk).1;
        if read.tree != theirs.tree {
            steps.which(&read, context);
        }
    };
    everywhere(&before, open, act, check);
    everywhere(&before, open_unfinished, act, check);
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
        everywhere(&before, open, act, |disk, case| {
            let context = &case.text;
            assert!(has(&disk, b"{ damaged"), "{context}");
            assert!(has(&disk, &copy), "{context}");
            // Done, or the same question again.
            match start(&share(disk)) {
                Opened::Ready(_, read, _) if use_copy => {
                    assert_eq!(steps.which(&read, context).0, 0);
                }
                Opened::Ready(_, read, _) => assert!(read.tree.children(None).is_empty()),
                Opened::Problem(recovery) => {
                    // With a copy to use, the file only moves when the copy is ready.
                    let missing = matches!(recovery.problem(), Problem::Missing { .. });
                    assert!(!(use_copy && missing), "{context}");
                }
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
    everywhere(&before, open, act, |disk, case| {
        let context = &case.text;
        assert!(has(&disk, &secrets), "{context}");
        let opened = open_on(Box::new(disk), work()).unwrap();
        // The new passwords, none, or the old ones that are unreadable here.
        steps.which(&ready(opened).1, context);
    });
}

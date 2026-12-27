//! The strength of the master password, and what the end of the program says when it was changed
//! after a failed save.

use mrx_core::Document;
use mrx_store::Kdf;

use super::*;
use crate::saver::master::RELEASE_KDF;

/// The numbers of the plan: 128 MiB and three rounds for each try. The tests take less.
#[test]
fn the_program_makes_a_password_slow_to_guess() {
    let demanded = Kdf {
        m_kib: 131_072,
        t: 3,
        p: 1,
    };
    assert_eq!(RELEASE_KDF, demanded);
}

/// The change saves the document first, so the last word about it is its own.
#[test]
fn a_change_of_the_master_password_knows_about_the_document() {
    let new_disk = || FailingDisk::new::<String>([]);
    for works_again in [true, false] {
        let disk = Disk::new(Mutex::new(new_disk()));
        let of_store = disk.clone();
        let started = start(Path::new("not used"), move || {
            mrx_store::open_on(Box::new(of_store.clone()), Arc::new(NoProtector))
        });
        assert!(started.first.blocking_recv().is_ok());
        let document = || {
            let Document { tree, secrets, .. } = Document::default();
            Part::Connections { tree, secrets }
        };
        *disk.lock().unwrap() = new_disk().stop_after(0);
        let saved = started.saver.save(document()).blocking_recv();
        assert!(saved.unwrap().is_err());
        if works_again {
            *disk.lock().unwrap() = new_disk();
        }
        let change = MasterChange::TurnOn {
            new: "correct horse battery".into(),
            delete: Vec::new(),
        };
        let changed = started.saver.change_master(vec![document()], change);
        let changed = changed.blocking_recv().unwrap();
        assert_eq!(changed.is_on, works_again);
        let ended = started.end.finish(LONG);
        match works_again {
            true => assert_eq!(ended, End::Done),
            false => assert!(matches!(ended, End::Failed(_)), "{ended:?}"),
        }
    }
}

/// The disk works for a while and then does nothing more, not even a deletion.
#[test]
fn open_files_that_stay_are_named_next_to_the_reason() {
    let password = || "correct horse battery".into();
    let mut named = 0;
    for works in 1..12 {
        let disk = Disk::new(Mutex::new(FailingDisk::new::<String>([])));
        let of_store = disk.clone();
        let started = start(Path::new("not used"), move || {
            mrx_store::open_on(Box::new(of_store.clone()), Arc::new(NoProtector))
        });
        assert!(started.first.blocking_recv().is_ok());
        let change = |change| {
            let changed = started.saver.change_master(Vec::new(), change);
            changed.blocking_recv().unwrap()
        };
        let on = change(MasterChange::TurnOn {
            new: password(),
            delete: Vec::new(),
        });
        assert!(on.is_on && on.still_open.is_empty());
        let files = disk.lock().unwrap().files();
        *disk.lock().unwrap() = FailingDisk::new(files).fail(works..1000);
        let off = change(MasterChange::TurnOff { old: password() });
        let mut left: Vec<_> = disk.lock().unwrap().files().into_keys().collect();
        left.retain(|name| !name.starts_with("vault.mrx"));
        if off.result.is_err() {
            assert_eq!(off.still_open, left, "{works}");
            assert!(off.is_on, "{works}");
            named += usize::from(!left.is_empty());
        }
    }
    assert!(named > 1, "{named}");
}

/// Nothing was saved before, but the program must not end in the middle of this.
#[test]
fn the_end_waits_for_a_change_of_the_master_password() {
    let disk = Disk::new(Mutex::new(FailingDisk::new::<String>([])));
    let started = start(Path::new("not used"), move || {
        mrx_store::open_on(Box::new(disk.clone()), Arc::new(NoProtector))
    });
    assert!(started.first.blocking_recv().is_ok());
    let change = MasterChange::TurnOn {
        new: "correct horse battery".into(),
        delete: Vec::new(),
    };
    let mut changed = started.saver.change_master(Vec::new(), change);
    assert_eq!(started.end.finish(LONG), End::Done);
    assert!(changed.try_recv().expect("it is not done").is_on);
}

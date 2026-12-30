//! When there is a copy, and what it does not take the place of.

use super::*;
use mrx_store::{Keep, connections_to_json};

/// Somebody went back to version 1 and changed something: both files stay.
#[test]
fn another_old_copy_is_not_replaced() {
    for old in Old::all() {
        let (mut files, name) = (old.files, old.name);
        files.insert(old.copy.to_owned(), b"from an earlier upgrade".to_vec());
        let disk = share(FailingDisk::new(files.clone()));
        save_all(&mut store(&disk), &changed(&old.document));
        let after = files_of(&disk);
        assert!(after[old.copy] == files[name]);
        let aside = named(&after, &format!("{name}.outside-"));
        assert_eq!(aside, [b"from an earlier upgrade"]);
    }
}

#[test]
fn a_file_of_this_version_gets_no_copy() {
    let (document, _) = example();
    for with_password in [false, true] {
        let disk = share(FailingDisk::new::<String>([]));
        let mut first = store(&disk);
        if with_password {
            turn_on(&mut first, &[]).unwrap();
        }
        save_all(&mut first, &document);
        drop(first);
        save_all(&mut store(&disk), &changed(&document));
        assert!(files_of(&disk).keys().all(|name| !name.contains(".v")));
    }
}

/// Of the update before this one. Going back to that program needs it.
#[test]
fn the_copy_of_an_earlier_update_stays() {
    let (mut files, document) = vault_files(3);
    let earlier = [1, 2].map(|program| (copy_of_vault(program), vault_files(program).0));
    for (copy, earlier) in &earlier {
        files.insert((*copy).to_owned(), earlier[VAULT].clone());
    }
    let disk = share(FailingDisk::new(files.clone()));
    save_all(&mut store(&disk), &changed(&document));
    let after = files_of(&disk);
    for (copy, earlier) in &earlier {
        assert!(after[*copy] == earlier[VAULT]);
    }
    assert!(after[copy_of_vault(3)] == files[VAULT]);
    assert_eq!(after.len(), 5, "{:?}", names(&after));
}

/// The master password compares what it reads back with what was saved.
#[test]
fn what_is_over_a_limit_does_not_stop_a_change() {
    let (mut document, id) = example();
    let session = &mut document.session;
    session.folders = [(id, vec!["x".repeat(5000), "~/billing".to_owned()])].into();
    session.launch = [(mrx_core::Agent::Claude, "x".repeat(5000))].into();
    let disk = share(FailingDisk::new::<String>([]));
    let mut store = store(&disk);
    save_all(&mut store, &document);
    document.session.tidy();
    assert_eq!(turn_on(&mut store, &[]).unwrap(), []);
    assert!(read(&disk).1 == document);
    let mut session = document.session.clone();
    session.launch = [(mrx_core::Agent::Claude, "x".repeat(5000))].into();
    store.save(Part::Session(session)).unwrap();
    assert_eq!(super::master::off(&mut store).unwrap(), []);
    assert!(read(&disk).1 == document);
}

/// The answer to a conflict writes the vault, too.
#[test]
fn keeping_the_vault_keeps_its_old_file() {
    for version in PROGRAMS {
        let (mut files, document) = vault_files(version);
        let theirs = connections_to_json(&changed(&document).tree).unwrap();
        files.insert(TREE.to_owned(), theirs.to_vec());
        let disk = share(FailingDisk::new(files.clone()));
        let opened = conflict(start(&disk)).resolve(&MASTER.into(), Keep::Vault);
        let (_, kept, _) = ready(opened.ok().unwrap());
        assert!(kept == document);
        let after = files_of(&disk);
        assert!(after[copy_of_vault(version)] == files[VAULT] && after[VAULT] != files[VAULT]);
        assert_eq!(
            named(&after, "connections.json.outside-"),
            [theirs.to_vec()]
        );
    }
}

/// `Store::keep_mine` writes the old bytes, so they are still to be kept.
#[test]
fn a_file_that_was_put_back_is_still_an_old_one() {
    for old in Old::all().into_iter().filter(|old| old.name != VAULT) {
        let disk = share(FailingDisk::new(old.files.clone()));
        let mut store = store(&disk);
        put(&disk, old.name, b"theirs");
        let file = match old.name {
            TABS => DataFile::Session,
            _ => DataFile::Connections,
        };
        store.keep_mine(file).unwrap();
        store.save(old.part(&changed(&old.document))).unwrap();
        assert!(files_of(&disk)[old.copy] == old.files[old.name]);
    }
}

/// Nobody hears of tabs that are not saved, so a copy without its file must not stop them.
#[test]
fn a_copy_without_its_file_does_not_stop_the_tabs() {
    let (old, document) = open_files(3);
    for start_without in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        for (name, content) in &old {
            std::fs::write(path(name), content).unwrap();
        }
        let (mut store, ..) = open(dir.path());
        save_all(&mut store, &changed(&document));
        drop(store);
        let opened = if start_without {
            std::fs::write(path(TABS), "{ damaged").unwrap();
            let question = recovery(mrx_store::open(dir.path(), home()).unwrap());
            question.set_aside().unwrap()
        } else {
            for name in [TABS, "session.json.bak"] {
                std::fs::remove_file(path(name)).unwrap();
            }
            mrx_store::open(dir.path(), home()).unwrap()
        };
        let (mut store, ..) = ready(opened);
        for active in [Some(0), None] {
            let mut session = document.session.clone();
            session.active = active;
            store.save(Part::Session(session.clone())).unwrap();
            assert!(files(dir.path())[copy_of_tabs(3)] == old[TABS]);
            assert!(session_from_json(&files(dir.path())[TABS]).unwrap() == session);
        }
        drop(store);
        assert!(open(dir.path()).1.session == document.session);
    }
}

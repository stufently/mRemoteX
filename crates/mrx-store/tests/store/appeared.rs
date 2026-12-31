//! Something else in the folder has changed while a person thinks about a problem.

use super::question::{ANSWERS, NAME, ask, assert_locked};
use super::*;

use mrx_store::{Opened, Problem};

/// The three files of the problem are as they were, but the folder is not.
#[test]
fn a_vault_that_appears_is_not_passed_by() {
    for name in ["vault.mrx", "vault.mrx.bak", "vault.mrx.new"] {
        for answer in ANSWERS {
            let (dir, _) = folder();
            fs::write(dir.path().join(NAME), "{").unwrap();
            let question = ask(dir.path());
            let mut expected = files(dir.path());
            let content = vault();
            fs::write(dir.path().join(name), &content).unwrap();
            // An interrupted rename is finished.
            expected.insert(name.trim_end_matches(".new").to_owned(), content);
            let opened = answer(question).unwrap();
            assert!(matches!(opened, Opened::Locked(_)), "{name}");
            assert!(files(dir.path()) == expected, "{name}");
            assert_locked(dir.path());
        }
    }
}

#[test]
fn a_newer_file_that_appears_stops_the_answer() {
    let sealed = b"MRXSTORE\x02\0\0\0 only a newer version knows".as_slice();
    let json = br#"{"version": 4, "future": []}"#.as_slice();
    for (file, content, newer) in [
        (DataFile::Vault, sealed, 2),
        (DataFile::Secrets, sealed, 2),
        (DataFile::Connections, json, 4),
        (DataFile::Session, json, 4),
    ] {
        for answer in ANSWERS {
            let (dir, _) = folder();
            fs::write(dir.path().join(NAME), "{").unwrap();
            let question = ask(dir.path());
            fs::write(dir.path().join(file.name()), content).unwrap();
            let before = files(dir.path());
            let error = answer(question).err().expect("a newer file was ignored");
            assert!(
                matches!(error, OpenError::Newer { file: named, version } if (named, version) == (file, newer)),
                "{error:?}"
            );
            assert!(files(dir.path()) == before, "{file:?}");
        }
    }
}

/// The next question is about the file that comes first, and this one is asked later.
#[test]
fn another_problem_that_appears_is_asked_first() {
    for answer in ANSWERS {
        let (dir, _) = folder();
        fs::write(dir.path().join(NAME), "{").unwrap();
        let question = ask(dir.path());
        fs::write(dir.path().join("connections.json"), "{").unwrap();
        let before = files(dir.path());
        let first = recovery(answer(question).unwrap());
        let file = DataFile::Connections;
        let previous_copy = true;
        assert_eq!(
            first.problem(),
            &Problem::Damaged {
                file,
                previous_copy
            }
        );
        assert!(files(dir.path()) == before);
    }
}

/// Of a file that this program has not saved yet. The saves after the first one would
/// write over it, and turning the master password on would erase it.
#[test]
fn a_copy_that_appears_stops_the_first_save() {
    for file in [
        DataFile::Connections,
        DataFile::Secrets,
        DataFile::Session,
        DataFile::KnownHosts,
    ] {
        for end in [".bak", ".new", ".v1"] {
            // No save writes over that one, and nobody would hear of an error.
            if (file, end) == (DataFile::Session, ".v1") {
                continue;
            }
            let dir = tempfile::tempdir().unwrap();
            let theirs = files(folder().0.path())[file.name()].clone();
            let (mut store, ..) = open(dir.path());
            fs::write(dir.path().join(format!("{}{end}", file.name())), &theirs).unwrap();
            let before = files(dir.path());
            let (document, _) = example();
            let save = |store: &mut mrx_store::Store| {
                store.save(match file {
                    DataFile::Session => Part::Session(document.session.clone()),
                    DataFile::KnownHosts => Part::KnownHosts(document.known_hosts.clone()),
                    _ => connections(&document),
                })
            };
            let error = save(&mut store).unwrap_err();
            assert!(
                matches!(error, StoreError::ChangedOutside(named) if named == file),
                "{error:?}"
            );
            assert!(files(dir.path()) == before, "{file:?}{end}");
            let kept = store.keep_mine(file);
            if file == DataFile::KnownHosts {
                assert!(matches!(kept, Err(StoreError::ChangedOutside(_))));
                assert!(files(dir.path()) == before);
                continue;
            }
            kept.unwrap();
            save(&mut store).unwrap();
            save_all(&mut store, &document);
            let outside = format!("{}.outside-", file.name());
            assert_eq!(named(&files(dir.path()), &outside), [theirs]);
        }
    }
}

/// A program that syncs the folder has removed the file, and its own one is not renamed yet.
#[test]
fn an_unfinished_foreign_file_is_kept() {
    for file in [DataFile::Connections, DataFile::Secrets, DataFile::Session] {
        let theirs = files(folder().0.path())[file.name()].clone();
        let (dir, document) = folder();
        let (mut store, ..) = open(dir.path());
        let path = dir.path().join(file.name());
        let mine = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        fs::write(dir.path().join(format!("{}.new", file.name())), &theirs).unwrap();
        store.keep_mine(file).unwrap();
        let after = files(dir.path());
        assert_eq!(after[file.name()], mine);
        let outside = format!("{}.outside-", file.name());
        assert!(named(&after, &outside) == [theirs], "{file:?}");
        save_all(&mut store, &document);
        drop(store);
        assert!(open(dir.path()).1 == document);
    }
}

/// Nobody hears of tabs that are not saved. It has the name of a copy that this program makes.
#[test]
fn an_old_version_of_somebody_else_does_not_stop_the_tabs() {
    let tabs = files(folder().0.path())["session.json"].clone();
    let (document, _) = example();
    for theirs in [tabs, b"{ of somebody else }".to_vec()] {
        for is_there_before in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let put = || fs::write(dir.path().join("session.json.v1"), &theirs).unwrap();
            if is_there_before {
                put();
            }
            let (mut store, ..) = open(dir.path());
            put();
            for active in [Some(0), None] {
                let mut session = document.session.clone();
                session.active = active;
                store.save(Part::Session(session)).unwrap();
            }
            drop(store);
            assert!(files(dir.path())["session.json.v1"] == theirs);
            let mut saved = document.session.clone();
            saved.active = None;
            assert!(open(dir.path()).1.session == saved);
        }
    }
}

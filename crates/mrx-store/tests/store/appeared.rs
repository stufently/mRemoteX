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
    let json = br#"{"version": 2, "future": []}"#.as_slice();
    for (file, content) in [
        (DataFile::Vault, sealed),
        (DataFile::Secrets, sealed),
        (DataFile::Connections, json),
        (DataFile::Session, json),
    ] {
        for answer in ANSWERS {
            let (dir, _) = folder();
            fs::write(dir.path().join(NAME), "{").unwrap();
            let question = ask(dir.path());
            fs::write(dir.path().join(file.name()), content).unwrap();
            let before = files(dir.path());
            let error = answer(question).err().expect("a newer file was ignored");
            assert!(
                matches!(error, OpenError::Newer { file: named, version: 2 } if named == file),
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

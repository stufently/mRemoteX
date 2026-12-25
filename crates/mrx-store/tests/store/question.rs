//! What happens to the folder while a person thinks about a problem.

use super::*;
use std::path::Path;

use mrx_store::{Opened, Problem, Recovery};

pub type Answer = fn(Box<Recovery>) -> Result<Opened, OpenError>;

pub const ANSWERS: [Answer; 2] = [Recovery::use_previous_copy, Recovery::set_aside];
pub const NAME: &str = "known_hosts.json";

pub fn ask(dir: &Path) -> Box<Recovery> {
    recovery(mrx_store::open(dir, home()).unwrap())
}

pub fn assert_locked(dir: &Path) {
    let error = mrx_store::open(dir, home()).err().unwrap();
    assert!(matches!(error, OpenError::InUse { .. }), "{error:?}");
}

/// A key was revoked on another computer, and the file comes back without it.
#[test]
fn a_repaired_file_is_not_replaced() {
    let repaired = br#"{"version": 1, "hosts": []}"#;
    for damaged in [true, false] {
        for unfinished in [false, true] {
            for answer in ANSWERS {
                let (dir, _) = folder();
                let path = dir.path().join(NAME);
                if damaged {
                    fs::write(&path, "{").unwrap();
                } else {
                    fs::remove_file(&path).unwrap();
                }
                let question = ask(dir.path());
                // A whole `.new` is the file if there is no other.
                let as_new = unfinished && !damaged;
                let name = if as_new {
                    format!("{NAME}.new")
                } else {
                    NAME.to_owned()
                };
                fs::write(dir.path().join(name), repaired).unwrap();
                let mut expected = files(dir.path());
                if as_new {
                    let new = expected.remove(&format!("{NAME}.new")).unwrap();
                    expected.insert(NAME.to_owned(), new);
                }

                let (_store, document, _) = ready(answer(question).unwrap());
                assert_eq!(document.known_hosts, []);
                assert_eq!(files(dir.path()), expected);
                assert_locked(dir.path());
            }
        }
    }
}

/// Any other change is a new question, and the folder stays as it is.
#[test]
fn a_changed_folder_is_asked_about_again() {
    let copy = format!("{NAME}.bak");
    let new = format!("{NAME}.new");
    let good = br#"{"version": 1, "hosts": []}"#.as_slice();
    let file = DataFile::KnownHosts;
    let damaged = |previous_copy| Problem::Damaged {
        file,
        previous_copy,
    };
    for (name, content, expected) in [
        (NAME, Some(b"{ other".as_slice()), damaged(true)),
        (NAME, None, Problem::Missing { file }),
        (&copy, Some(good), damaged(true)),
        (&copy, Some(b"{"), damaged(false)),
        (&copy, None, damaged(false)),
        (&new, Some(good), damaged(true)),
        (&new, Some(b"{"), damaged(true)),
    ] {
        for answer in ANSWERS {
            let (dir, _) = folder();
            fs::write(dir.path().join(NAME), "{").unwrap();
            let question = ask(dir.path());
            let path = dir.path().join(name);
            match content {
                Some(content) => fs::write(path, content).unwrap(),
                None => fs::remove_file(path).unwrap(),
            }
            let before = files(dir.path());
            let again = recovery(answer(question).unwrap());
            assert_eq!(again.problem(), &expected, "{name}");
            assert_eq!(files(dir.path()), before, "{name}");
            assert_locked(dir.path());
            // This time nothing changes meanwhile.
            ready(again.set_aside().unwrap());
        }
    }
}

/// Longer than anything that is read, so only its length is known.
#[test]
fn a_file_that_is_too_long_can_be_answered() {
    let long = mrx_store::MAX_FILE as u64 + 1;
    let file = DataFile::KnownHosts;
    let (copy, new) = (format!("{NAME}.bak"), format!("{NAME}.new"));
    let damaged = |previous_copy| Problem::Damaged {
        file,
        previous_copy,
    };
    // Which file is too long, what is deleted, and the problem.
    for (name, deleted, expected) in [
        (NAME, None, damaged(true)),
        (NAME, Some(&copy), damaged(false)),
        (&copy, Some(&NAME.to_owned()), damaged(false)),
        (&new, Some(&NAME.to_owned()), Problem::Missing { file }),
    ] {
        for answer in ANSWERS {
            let (dir, _) = folder();
            if let Some(deleted) = deleted {
                fs::remove_file(dir.path().join(deleted)).unwrap();
            }
            let file = fs::File::create(dir.path().join(name)).unwrap();
            file.set_len(long).unwrap();
            drop(file);
            if name == NAME {
                // It must not take the place of the long file, which would be lost.
                let unfinished = br#"{"version": 1, "hosts": []}"#;
                fs::write(dir.path().join(&new), unfinished).unwrap();
            }
            let question = ask(dir.path());
            assert_eq!(question.problem(), &expected);
            let use_copy = answer as usize == ANSWERS[0] as usize;
            if use_copy && expected == damaged(false) {
                continue;
            }
            let (_, document, _) = ready(answer(question).unwrap());
            assert_eq!(document.known_hosts.len(), usize::from(use_copy), "{name}");
            let names = fs::read_dir(dir.path()).unwrap().map(Result::unwrap);
            let kept = names.filter(|entry| entry.metadata().unwrap().len() == long);
            // An unfinished file is no data.
            assert_eq!(kept.count(), usize::from(name != new), "{name}");
        }
    }
}

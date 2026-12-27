//! A synchronization puts something else into a file that a person has agreed to delete, before
//! any read: between the question and the answer, while the key is made, or right before the end.

use super::losses::{two_documents, vault_of};
use super::question::Repaired;
use super::unreadable::without;
use super::*;
use mrx_store::{MasterError, ShownFile};
use std::sync::atomic::{AtomicUsize, Ordering};

const THEIRS: &[u8] = b"nobody has seen this";
const OLD: &str = "vault.mrx.v1";

type Act = fn(Opened, &[ShownFile]) -> Result<Vec<Warning>, MasterError>;

/// A folder, what is done there, the files to agree to, and one that somebody replaces.
struct Case {
    files: FailingDisk,
    act: Act,
    agreed: Vec<ShownFile>,
    replaced: &'static str,
}

fn on(opened: Opened, agreed: &[ShownFile]) -> Result<Vec<Warning>, MasterError> {
    let mut store = ready(opened).0;
    let result = turn_on(&mut store, agreed);
    assert_eq!(store.has_master_password(), result.is_ok());
    result
}

fn changed(opened: Opened, agreed: &[ShownFile]) -> Result<Vec<Warning>, MasterError> {
    change(&mut unlock(opened).unwrap().0, agreed)
}

fn over(opened: Opened, agreed: &[ShownFile]) -> Result<Vec<Warning>, MasterError> {
    // What has come after it can be anything, also a new question.
    let opened = locked(opened).start_over(agreed);
    opened.map(|_| Vec::new()).map_err(|(_, error)| error)
}

fn cases() -> [Case; 3] {
    let (old, document) = two_documents();
    let (open, vault) = (saved(&[&old, &document]), vault_of(&[&old, &document]));
    let with = |files: &FailingDisk, names: &[&str]| {
        let mut files = files.files();
        files.extend(
            names
                .iter()
                .map(|name| ((*name).to_owned(), b"old".to_vec())),
        );
        FailingDisk::new(files)
    };
    // Others come after it, so there is time between the last look at all and the end of each.
    let extra = ["connections.json.outside-1", "session.json.damaged-1", OLD];
    let to_turn_on = with(&open, &extra);
    let older = ["vault.mrx.locked-1", "vault.mrx.outside-1", OLD];
    let to_change = with(&vault, &older);
    let both = with(&vault, &[]).files().into_iter().chain(open.files());
    let both = FailingDisk::new(both);
    let waiting = locked(start(&share(both.clone())));
    [
        Case {
            agreed: shown(&store(&share(to_turn_on.clone())), &extra),
            files: to_turn_on,
            act: on,
            replaced: extra[0],
        },
        Case {
            agreed: shown(&unlock(start(&share(to_change.clone()))).unwrap().0, &older),
            files: to_change,
            act: changed,
            replaced: older[0],
        },
        Case {
            files: both,
            act: over,
            agreed: waiting.open_files().unwrap(),
            replaced: "connections.json.bak",
        },
    ]
}

/// Calls `check` with the result, the files after it and `Repaired::late`, for each read.
fn before_every_read(
    case: &Case,
    check: impl Fn(Result<Vec<Warning>, MasterError>, &FailingDisk, bool, &str),
) {
    for before in 0.. {
        let disk = share(case.files.clone());
        let (reads, late) = (Arc::new(AtomicUsize::new(0)), Arc::default());
        let own = Repaired {
            disk: disk.clone(),
            name: case.replaced,
            reads: reads.clone(),
            before,
            content: THEIRS.to_vec(),
            late: Arc::clone(&late),
        };
        let result = (case.act)(open_on(Box::new(own), home()).unwrap(), &case.agreed);
        if reads.load(Ordering::Relaxed) <= before {
            break;
        }
        let context = format!("{}, before read {before}", case.replaced);
        check(result, &look(&disk), late.load(Ordering::Relaxed), &context);
    }
}

#[test]
fn only_what_was_shown_is_deleted() {
    for case in cases() {
        // Without them. One that has gone meanwhile is no error.
        let disk = share(case.files.clone());
        assert_eq!((case.act)(start(&disk), &case.agreed).unwrap(), []);
        assert!(!look(&disk).files().contains_key(case.replaced));
        let mut files = case.files.files();
        files.remove(case.replaced);
        let disk = share(FailingDisk::new(files));
        assert_eq!((case.act)(start(&disk), &case.agreed).unwrap(), []);

        let refused = AtomicUsize::new(0);
        before_every_read(&case, |result, after, late, context| {
            assert!(after.files()[case.replaced] == THEIRS, "{context}");
            match result {
                Ok(_) => assert!(late, "{context}: nobody knows that it is there"),
                Err(MasterError::FilesLeft(names)) => {
                    assert_eq!(names, [case.replaced], "{context}");
                    let vault = "vault.mrx";
                    let (now, before) = (after.files(), case.files.files());
                    assert!(now.get(vault) == before.get(vault), "{context}");
                    refused.fetch_add(1, Ordering::Relaxed);
                }
                Err(error) => panic!("{context}: {error:?}"),
            }
        });
        assert!(refused.into_inner() > 10, "{}", case.replaced);
    }
}

/// It was emptied, but perhaps only for this start, so it goes without a question. Not if
/// something comes back.
#[test]
fn an_emptied_vault_goes_only_while_it_is_empty() {
    for mut case in cases().into_iter().take(2) {
        let mut files = case.files.files();
        // While the program looks at the second one, something can come into the first.
        for name in [OLD, "vault.mrx.v2"] {
            files.insert(name.to_owned(), Vec::new());
        }
        case.files = FailingDisk::new(files);
        case.agreed.retain(|file| file.name() != OLD);
        case.replaced = OLD;
        let disk = share(case.files.clone());
        assert_eq!((case.act)(start(&disk), &case.agreed).unwrap(), []);
        assert!(!look(&disk).files().contains_key(OLD));
        before_every_read(&case, |result, after, _, context| {
            assert!(after.files()[OLD] == THEIRS, "{context}");
            match result {
                Ok(warnings) => {
                    let left = Warning::OldPasswordLeft(OLD.to_owned());
                    assert_eq!(warnings, [left], "{context}");
                }
                Err(MasterError::FilesLeft(names)) => assert_eq!(names, [OLD], "{context}"),
                Err(error) => panic!("{context}: {error:?}"),
            }
        });
    }
}

/// Nobody knows what the answer would be about.
#[test]
fn a_file_that_cannot_be_read_is_not_deleted() {
    for case in cases().into_iter().take(2) {
        let disk = share(case.files.clone());
        let mut opened = open_on(without(&disk, case.replaced), home()).unwrap();
        // The question shows it all the same.
        let agreed = match opened {
            Opened::Ready(store, document, warnings) => {
                let agreed = shown(&store, &[case.replaced]);
                opened = Opened::Ready(store, document, warnings);
                agreed
            }
            locked => {
                let (store, document, warnings) = unlock(locked).unwrap();
                let agreed = shown(&store, &[case.replaced]);
                drop((store, document, warnings));
                opened = open_on(without(&disk, case.replaced), home()).unwrap();
                agreed
            }
        };
        let agreed = [&agreed[..], &case.agreed[1..]].concat();
        let error = (case.act)(opened, &agreed).unwrap_err();
        assert!(
            matches!(&error, MasterError::FilesLeft(names) if *names == [case.replaced]),
            "{error:?}"
        );
        assert!(look(&disk).files() == case.files.files());
    }
}

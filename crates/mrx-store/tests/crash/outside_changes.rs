//! Another program changes the folder while the master password is turned on. Nobody has read what
//! it writes, so all of it stays.

use super::losses::two_documents;
use super::question::Repaired;
use super::unreadable::{Read, Reads};
use super::*;
use mrx_store::MasterError;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const THEIRS: &[u8] = b"nobody has seen this";

type Result = std::result::Result<Vec<Warning>, MasterError>;

/// Calls `check` with the result, the files after it and `Repaired::late`, for each read after
/// the start.
fn before_every_read(
    files: &FailingDisk,
    name: &'static str,
    check: impl Fn(Result, &FailingDisk, bool, &str),
) {
    let open = |before| {
        let disk = share(files.clone());
        let (reads, late) = (Arc::new(AtomicUsize::new(0)), Arc::default());
        let own = Repaired {
            disk: disk.clone(),
            name,
            reads: reads.clone(),
            before,
            content: THEIRS.to_vec(),
            late: Arc::clone(&late),
        };
        let store = ready(open_on(Box::new(own), home()).unwrap()).0;
        (disk, reads, late, store)
    };
    let started = open(usize::MAX).1.load(Ordering::Relaxed);
    for before in started.. {
        let (disk, reads, late, mut store) = open(before);
        let result = turn_on(&mut store, &[]);
        if reads.load(Ordering::Relaxed) <= before {
            assert!(before > started + 10, "{name}: {before}");
            break;
        }
        let context = format!("{name}, before read {before}");
        check(result, &look(&disk), late.load(Ordering::Relaxed), &context);
    }
}

/// The file of the last save, and a copy of a file that this program does not have.
#[test]
fn turning_on_deletes_no_open_file_of_somebody_else() {
    let (old, document) = two_documents();
    let files = saved(&[&old, &document]);
    let mut others = files.files();
    others.retain(|name, _| !name.starts_with("known_hosts.json"));
    for (files, name) in [
        (files, "connections.json"),
        (FailingDisk::new(others), "known_hosts.json.bak"),
    ] {
        before_every_read(&files, name, |result, after, late, context| {
            let now = after.files().remove(name);
            assert!(now.as_deref() == Some(THEIRS), "{context}: it is gone");
            match result {
                Ok(warnings) => {
                    let left = Warning::OpenFileLeft(name.to_owned());
                    assert!(late || warnings.contains(&left), "{context}: {warnings:?}");
                }
                Err(MasterError::Store(StoreError::ChangedOutside(file))) => {
                    assert!(name.starts_with(file.name()), "{context}: {file:?}");
                }
                Err(error) => panic!("{context}: {error:?}"),
            }
        });
    }
}

/// It comes after the first look at these files, and the key takes a while.
#[test]
fn a_readable_file_that_comes_during_the_key_is_asked_about() {
    let (old, document) = two_documents();
    let before = saved(&[&old, &document]);
    let (disk, name) = (share(before.clone()), "connections.json.outside-9");
    let is_open = Arc::new(AtomicBool::new(false));
    let (theirs, armed) = (disk.clone(), is_open.clone());
    // After the start only the list for the vault needs this copy, right before the key.
    let own = Reads(disk.clone(), move |read: &str, content: Read| {
        if read == "connections.json.bak" && armed.swap(false, Ordering::Relaxed) {
            replace_outside(&theirs, name, THEIRS);
        }
        content
    });
    let mut store = ready(open_on(Box::new(own), home()).unwrap()).0;
    is_open.store(true, Ordering::Relaxed);
    let error = turn_on(&mut store, &[]).unwrap_err();
    assert!(
        matches!(&error, MasterError::FilesLeft(names) if *names == [name]),
        "{error:?}"
    );
    let mut expected = before.files();
    expected.insert(name.to_owned(), THEIRS.to_vec());
    assert!(look(&disk).files() == expected && !store.has_master_password());
}

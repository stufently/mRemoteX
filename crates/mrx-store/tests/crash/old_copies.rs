//! Copies of a vault from before an upgrade, on a disk that does not do what it should.

use super::losses::{two_documents, vault_of};
use super::meddler::{brings, lies, meddled, not_flushed};
use super::*;
use mrx_store::{DataFile, MasterError};

const OLD: &str = "vault.mrx.v1";

/// With every name that a former password could open.
fn before() -> (FailingDisk, Document) {
    let (old, document) = two_documents();
    let mut files = vault_of(&[&old, &document]).files();
    files.insert(OLD.to_owned(), files["vault.mrx.bak"].clone());
    (FailingDisk::new(files), document)
}

/// After a power loss the content can be back, under a password that nobody asks for any more.
#[test]
fn turning_off_needs_every_erase() {
    let (before, document) = before();
    let files = before.files();
    let off = |store: &mut Store| store.remove_master_password(&MASTER.into());
    let unfinished = "vault.mrx.v1.new";
    for name in ["vault.mrx.bak", OLD, unfinished] {
        // It comes after the start, which would erase it.
        let put = |disk: &Shared| {
            if name == unfinished {
                replace_outside(disk, name, &files["vault.mrx"]);
            }
        };
        // Once: the second attempt is a success.
        let (disk, opened) = meddled(&before, &format!("erase {name}"), not_flushed());
        let mut store = unlock(opened).unwrap().0;
        put(&disk);
        assert_eq!(off(&mut store).unwrap(), [], "{name}");
        let after = look(&disk).files();
        assert!(
            !after.keys().any(|name| name.starts_with("vault")),
            "{name}"
        );

        // Always: the master password stays on, and nothing is lost.
        let (disk, opened) = meddled(&before, &format!("never flushed {name}"), lies());
        let mut store = unlock(opened).unwrap().0;
        put(&disk);
        let error = off(&mut store).unwrap_err();
        let is_io = matches!(
            &error,
            MasterError::Store(StoreError::Io(DataFile::Vault, _))
        );
        assert!(is_io && store.has_master_password(), "{name}: {error:?}");
        drop(store);
        let after = look(&disk).files();
        let is_open = |name: &String| name.starts_with("connections") || name.starts_with("sec");
        assert!(!after.keys().any(is_open), "{name}");
        let (mut store, read, _) = unlock(start(&disk)).unwrap();
        assert!(read == document, "{name}");
        // Another try works.
        assert_eq!(off(&mut store).unwrap(), [], "{name}");
        assert!(restart(look(&disk)).1 == document, "{name}");
    }
}

/// The next start would give it the name of a copy.
#[test]
fn a_late_unfinished_copy_is_named() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let theirs = before.files()["vault.mrx"].clone();
    let name = "vault.mrx.v1.new";
    for after in [
        "write vault.mrx",
        "rename vault.mrx",
        "rename vault.mrx.bak",
    ] {
        let (disk, opened) = meddled(&before, after, brings(name, theirs.clone()));
        let mut store = unlock(opened).unwrap().0;
        let warnings = change(&mut store, &[]).unwrap();
        assert_eq!(
            warnings,
            [Warning::OldPasswordLeft(name.to_owned())],
            "{after}"
        );
        assert!(look(&disk).files()[name] == theirs, "{after}");
    }
}

/// Somebody replaces the copy with a link right after it was written.
#[test]
fn a_copy_that_becomes_a_link_stops_the_save() {
    let (old, newer) = two_documents();
    let mut files = saved(&[&old]).files();
    let tree = String::from_utf8(files["connections.json"].clone()).unwrap();
    let tree = tree
        .replace("\"version\": 2", "\"version\": 1")
        .into_bytes();
    files.insert("connections.json".to_owned(), tree.clone());
    let before = FailingDisk::new(files);
    for (after, works) in [("linked connections.json.v1", false), ("nothing", true)] {
        let (disk, opened) = meddled(&before, after, lies());
        let saved = ready(opened).0.save(connections(&newer));
        assert_eq!(saved.is_ok(), works, "{after}");
        assert_eq!(look(&disk).files()["connections.json"] == tree, !works);
    }
}

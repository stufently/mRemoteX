//! Errors of the disk that must not be taken for a success, or for a file that is not there.

use super::key_time::lost_rename;
use super::losses::{two_documents, vault_of};
use super::meddler::{brings, lies, meddled, not_flushed};
use super::*;
use mrx_store::{DataFile, MasterError, UnlockFailure};

/// After a power loss the content can be back. Without the vault the next start would open
/// it.
#[test]
fn a_new_start_needs_every_erase() {
    let (old, newer) = two_documents();
    let mut files = saved(&[&old, &newer]).files();
    files.insert("session.json.new".to_owned(), b"{ a.example".to_vec());
    let open: Vec<_> = files.keys().cloned().collect();
    assert!(open.len() > 5, "{open:?}");
    files.extend(vault_of(&[&old]).files());
    let before = FailingDisk::new(files.clone());
    for name in &open {
        let (disk, opened) = meddled(&before, &format!("erase {name}"), not_flushed());
        let waiting = locked(opened);
        let shown = waiting.open_files().unwrap();
        let (waiting, error) = waiting.start_over(&shown).err().expect(name);
        let file = match &error {
            MasterError::Store(StoreError::Io(file, _)) => file.name(),
            error => panic!("{name}: {error:?}"),
        };
        assert!(name.starts_with(file), "{name}: {error:?}");
        let after = look(&disk).files();
        assert!(after["vault.mrx"] == files["vault.mrx"], "{name}");
        // Again, with what the person has agreed to.
        let opened = waiting.start_over(&shown).ok().expect(name);
        assert!(ready(opened).1 == Document::default());
        let after = look(&disk).files();
        assert!(
            after
                .keys()
                .all(|name| name.starts_with("vault.mrx.locked-"))
        );
    }

    // The name has just become a link. It is gone, so this is no error.
    let (_, opened) = meddled(&before, "link connections.json", lies());
    let waiting = locked(opened);
    let shown = waiting.open_files().unwrap();
    assert!(waiting.start_over(&shown).is_ok());
}

/// The files are a part of what turning off writes, and a question would offer this part.
#[test]
fn an_unfinished_vault_that_cannot_be_read_is_an_error() {
    let (_, document) = two_documents();
    let before = FailingDisk::new(lost_rename(&document));
    let (disk, opened) = meddled(&before, "unreadable vault.mrx.new", lies());
    let failure = unlock(opened).err().unwrap();
    assert!(
        matches!(failure, UnlockFailure::Io(DataFile::Vault, _)),
        "{failure:?}"
    );
    assert!(look(&disk).files() == before.files());
    assert!(unlock(start(&disk)).unwrap().1 == document);

    // Too long is no vault of this program.
    let (disk, opened) = meddled(&before, "too long vault.mrx.new", lies());
    conflict(opened);
    assert!(look(&disk).files() == before.files());
}

/// The key takes a while, and a synchronization brings a vault under the old password.
#[test]
fn a_late_vault_with_the_old_password_is_named() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let theirs = before.files()["vault.mrx"].clone();
    let name = "vault.mrx.locked-9";
    for after in [
        "write vault.mrx",
        "rename vault.mrx",
        "rename vault.mrx.bak",
    ] {
        let (disk, opened) = meddled(&before, after, brings(name, theirs.clone()));
        let mut store = unlock(opened).unwrap().0;
        let warnings = change(&mut store, &[]).unwrap();
        assert_eq!(warnings, [Warning::OldPasswordLeft(name.to_owned())]);
        let files = look(&disk).files();
        assert!(files[name] == theirs, "{after}");
        assert!(opens(&files["vault.mrx"], NEW), "{after}");
    }
}

/// The previous copy cannot be replaced, and nobody knows whether it was emptied.
#[test]
fn a_copy_that_can_come_back_is_named() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let (first, end) = operations(
        &before,
        |disk| unlock(start(disk)).unwrap().0,
        |mut store| assert_eq!(change(&mut store, &[]).unwrap(), []),
    );
    let mut named = 0;
    for failed in first..end {
        let before = before.clone().fail([failed]);
        let (disk, opened) = meddled(&before, "erase vault.mrx.bak", not_flushed());
        let result = change(&mut unlock(opened).unwrap().0, &[]);
        let copy = look(&disk).files().remove("vault.mrx.bak");
        if copy.unwrap().is_empty() {
            let left = Warning::OldPasswordLeft("vault.mrx.bak".to_owned());
            assert_eq!(result.unwrap(), [left], "failed {failed}");
            named += 1;
        }
    }
    assert!(named > 0);
}

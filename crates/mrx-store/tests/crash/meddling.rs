//! Another program changes the folder in the middle of a transition, or the disk returns an
//! error although the work is done.

use super::losses::{two_documents, vault_of, with_content};
use super::meddler::{brings, lies, meddled};
use super::*;
use mrx_store::{DataFile, Keep, MasterError, Sums, UnlockFailure, vault_to_json};
use sha2::{Digest, Sha256};

fn is_changed_outside(error: &MasterError, file: DataFile) -> bool {
    matches!(error, MasterError::Store(StoreError::ChangedOutside(named)) if *named == file)
}

const TREE: &[u8] = br#"{"version": 1, "nodes": []}"#;

#[test]
fn another_vault_is_not_replaced_by_a_change() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let theirs = vault_with(&vault_to_json(&old, &Sums::new()).unwrap());
    let bring = brings("vault.mrx", theirs.clone());
    let (disk, opened) = meddled(&before, "write vault.mrx", bring);
    let mut store = unlock(opened).unwrap().0;
    let error = change(&mut store, &[]).unwrap_err();
    assert!(is_changed_outside(&error, DataFile::Vault), "{error:?}");
    let after = look(&disk).files();
    assert!(after["vault.mrx"] == theirs);
    assert!(after["vault.mrx.bak"] == before.files()["vault.mrx.bak"]);
    assert_eq!(after.len(), 2);
    store.keep_mine(DataFile::Vault).unwrap();
    drop(store);
    assert!(unlock(start(&disk)).unwrap().1 == document);
}

/// It opens with the password, but another document or another list of open files is in it.
#[test]
fn a_new_vault_with_something_else_is_not_used() {
    let (old, document) = two_documents();
    let before = saved(&[&old, &document]);
    let sums = before.files().into_iter();
    let list: Sums = sums
        .map(|(name, content)| (name, Sha256::digest(content).into()))
        .collect();
    for (read, list) in [(&old, list), (&document, Sums::new())] {
        let theirs = vault_with(&vault_to_json(read, &list).unwrap());
        let bring = brings("vault.mrx.new", theirs);
        let (disk, opened) = meddled(&before, "write vault.mrx", bring);
        let error = turn_on(&mut ready(opened).0, &[]).unwrap_err();
        assert!(
            matches!(
                error,
                MasterError::Store(StoreError::Io(DataFile::Vault, _))
            ),
            "{error:?}"
        );
        assert!(look(&disk).files() == before.files());
    }
}

/// Then an error is not an error.
#[test]
fn an_error_after_the_work_is_done_is_success() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    for after in ["rename vault.mrx", "rename vault.mrx.bak"] {
        let (disk, opened) = meddled(&before, after, lies());
        assert_eq!(change(&mut unlock(opened).unwrap().0, &[]).unwrap(), []);
        let files = look(&disk).files();
        assert!(files.values().all(|file| opens(file, NEW)), "{after}");
        assert_eq!(files.len(), 2);
    }
    for after in ["rename vault.mrx", "erase vault.mrx.bak", "erase vault.mrx"] {
        let (disk, opened) = meddled(&before, after, lies());
        let mut store = unlock(opened).unwrap().0;
        let off = store.remove_master_password(&MASTER.into());
        assert_eq!(off.unwrap(), [], "{after}");
        assert!(!store.has_master_password());
        assert!(ready(start(&disk)).1 == document, "{after}");
    }
}

#[test]
fn a_new_start_does_not_believe_an_error_either() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let (disk, opened) = meddled(&before, "rename vault.mrx.locked-*", lies());
    let (_, read, _) = ready(locked(opened).start_over(&[]).ok().unwrap());
    assert!(read == Document::default());
    assert_eq!(look(&disk).files().len(), 2);
}

/// Their tree appears while the key is made, and their vault while the files are written.
#[test]
fn turning_off_takes_nothing_from_others() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let bring = brings("connections.json", TREE.to_vec());
    let (disk, opened) = meddled(&before, "write vault.mrx", bring);
    let mut store = unlock(opened).unwrap().0;
    let error = store.remove_master_password(&MASTER.into()).unwrap_err();
    assert!(
        is_changed_outside(&error, DataFile::Connections),
        "{error:?}"
    );
    let after = look(&disk).files();
    assert!(after["connections.json"] == TREE);
    assert_eq!(after.len(), 3);
    drop(store);
    conflict(start(&disk));

    let theirs = vault_with(&vault_to_json(&old, &Sums::new()).unwrap());
    let bring = brings("vault.mrx", theirs.clone());
    let (disk, opened) = meddled(&before, "write connections.json", bring);
    let mut store = unlock(opened).unwrap().0;
    let error = store.remove_master_password(&MASTER.into()).unwrap_err();
    let MasterError::StillOpen { reason, files } = &error else {
        panic!("nobody knows about the open files: {error:?}");
    };
    assert!(is_changed_outside(reason, DataFile::Vault), "{error:?}");
    assert!(files.contains(&"connections.json".to_owned()), "{files:?}");
    assert!(store.has_master_password());
    assert!(look(&disk).files()["vault.mrx"] == theirs);
    drop(store);
    // Ours is only in the open files now, so they stay.
    let waiting = conflict(start(&disk));
    let opened = waiting
        .resolve(&MASTER.into(), Keep::OpenFiles)
        .ok()
        .unwrap();
    assert!(ready(opened).1 == document);
}

/// It changes after it was put away: the new version is not erased.
#[test]
fn an_answer_erases_only_what_it_has_kept() {
    let (old, newer) = two_documents();
    let mut files = saved(&[&newer]).files();
    files.extend(vault_of(&[&old]).files());
    let bring = brings("connections.json", TREE.to_vec());
    let (disk, opened) = meddled(&FailingDisk::new(files), "write vault.mrx", bring);
    let waiting = conflict(opened);
    let opened = waiting.resolve(&MASTER.into(), Keep::Vault).ok().unwrap();
    let (_, read, warnings) = ready(opened);
    assert!(read == old);
    assert!(warnings.contains(&Warning::OpenFileLeft("connections.json".to_owned())));
    assert!(look(&disk).files()["connections.json"] == TREE);
    let failure = locked(start(&disk)).unlock(&MASTER.into()).err().unwrap().1;
    assert!(matches!(failure, UnlockFailure::Conflict { .. }));
}

#[test]
fn a_file_that_comes_during_the_new_start_stops_it() {
    let (old, newer) = two_documents();
    let mut files = saved(&[&newer]).files();
    files.extend(vault_of(&[&old]).files());
    let vault = files["vault.mrx"].clone();
    let bring = brings("connections.json.bak", TREE.to_vec());
    let (disk, opened) = meddled(&FailingDisk::new(files), "erase session.json", bring);
    let waiting = locked(opened);
    let shown = waiting.open_files().unwrap();
    let (waiting, error) = waiting.start_over(&shown).err().unwrap();
    let theirs = "connections.json.bak".to_owned();
    assert!(matches!(&error, MasterError::FilesLeft(left) if *left == [theirs.clone()]));
    assert!(look(&disk).files()["vault.mrx"] == vault);
    let shown = waiting.open_files().unwrap();
    assert_eq!(names_of(&shown), [theirs]);
    assert!(ready(waiting.start_over(&shown).ok().unwrap()).1 == Document::default());
    assert!(
        with_content(&look(&disk))
            .iter()
            .all(|name| name.starts_with("vault.mrx.locked-"))
    );
}

/// Without the vault the next start would read it.
#[test]
fn the_rest_of_a_write_that_comes_last_stops_the_new_start() {
    let (old, newer) = two_documents();
    let mut files = saved(&[&newer]).files();
    files.extend(vault_of(&[&old]).files());
    let vault = files["vault.mrx"].clone();
    let bring = brings("session.json.new", b"{ cut".to_vec());
    let (disk, opened) = meddled(&FailingDisk::new(files), "erase secrets.mrx", bring);
    let waiting = locked(opened);
    let shown = waiting.open_files().unwrap();
    let (waiting, error) = waiting.start_over(&shown).err().unwrap();
    assert!(
        matches!(
            error,
            MasterError::Store(StoreError::Io(DataFile::Session, _))
        ),
        "{error:?}"
    );
    assert!(look(&disk).files()["vault.mrx"] == vault);
    assert!(waiting.start_over(&[]).is_ok());
}

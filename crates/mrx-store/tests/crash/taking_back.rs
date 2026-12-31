//! Another program writes an open file while turning off erases its own ones.

use std::sync::atomic::{AtomicBool, Ordering};

use super::losses::{two_documents, vault_of};
use super::meddler::{brings, meddled};
use super::*;
use mrx_store::{DataFile, MasterError};

const THEIRS: &[u8] = b"{ of somebody else }";

/// Turning off has failed, and its files go one after the other. Between them another program
/// saves one.
#[test]
fn an_open_file_that_changes_during_the_way_back_stays() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let off = |mut store: Box<Store>| store.remove_master_password(&MASTER.into());
    let open = |disk: &Shared| unlock(start(disk)).unwrap().0;
    let (first, end) = operations(&before, open, |store| {
        off(store).unwrap();
    });
    let mut brought = 0;
    for failed in first..end {
        let has_come = Arc::new(AtomicBool::new(false));
        let come = has_come.clone();
        let mut bring = brings("known_hosts.json", THEIRS.to_vec());
        let bring = Box::new(move |disk: &Shared, name: &str| {
            come.store(true, Ordering::Relaxed);
            bring(disk, name)
        });
        let before = before.clone().fail([failed]);
        let (disk, opened) = meddled(&before, "erase connections.json", bring);
        let result = off(unlock(opened).unwrap().0);
        if !has_come.load(Ordering::Relaxed) {
            continue;
        }
        brought += 1;
        assert!(has(&look(&disk), THEIRS), "failed {failed}");
        let Err(MasterError::StillOpen { files, .. }) = result else {
            panic!("failed {failed}: nobody knows about it");
        };
        assert_eq!(files, ["known_hosts.json"], "failed {failed}");
    }
    assert!(brought > 1, "{brought}");
}

/// An erased file can still be there without its content, and be used again.
fn put_empty_copies(disk: &Shared) {
    for name in ["connections.json.bak", "session.json.bak"] {
        replace_outside(disk, name, &[]);
    }
}

#[test]
fn a_copy_that_appears_while_the_empty_files_go_stops_turning_off() {
    let (old, document) = two_documents();
    let before = vault_of(&[&old, &document]);
    let bring = brings("session.json.bak", THEIRS.to_vec());
    let (disk, opened) = meddled(&before, "erase connections.json.bak", bring);
    let mut store = unlock(opened).unwrap().0;
    put_empty_copies(&disk);
    let error = store.remove_master_password(&MASTER.into()).unwrap_err();
    assert!(
        matches!(
            error,
            MasterError::Store(StoreError::ChangedOutside(DataFile::Session))
        ),
        "{error:?}"
    );
    assert!(store.has_master_password());
    assert!(look(&disk).files()["session.json.bak"] == THEIRS);
}

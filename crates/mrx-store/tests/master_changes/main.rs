//! Changing the master password, turning it off, and the ways out without it.

mod changing;
#[path = "../common/mod.rs"]
mod common;
mod lists;
mod resolving;
mod starting_over;
mod turning_off;
mod unfinished;

use std::fs;
use std::path::Path;

use mrx_core::Document;
use mrx_store::{
    DataFile, Keep, LockedStore, MasterError, Opened, Store, StoreError, UnlockFailure, Warning,
};
use tempfile::TempDir;

use common::*;

const OPEN: [&str; 4] = [
    "connections.json",
    "known_hosts.json",
    "secrets.mrx",
    "session.json",
];

fn start(dir: &Path) -> Opened {
    mrx_store::open(dir, home()).unwrap()
}

/// A vault and its previous copy, which has another document.
fn vault_folder() -> (TempDir, Document) {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, mut document, _) = open(dir.path());
    turn_on(&mut store, &[]).unwrap();
    save_all(&mut store, &Document::default());
    document.clone_from(&example().0);
    save_all(&mut store, &document);
    let id = server(&mut document, "b.example");
    set_password(&mut document, id, Some("two"));
    store.save(connections(&document)).unwrap();
    (dir, document)
}

fn unlocked(dir: &Path) -> Box<Store> {
    unlock(start(dir)).unwrap().0
}

/// The old vault came back after the master password was turned off and more was saved.
/// Gives what is in the vault, and in the open files.
fn returned() -> (TempDir, Document, Document) {
    let (dir, document) = vault_folder();
    let old = files(dir.path());
    let mut store = unlocked(dir.path());
    assert_eq!(store.remove_master_password(&MASTER.into()).unwrap(), []);
    let mut newer = document.clone();
    let id = server(&mut newer, "new.example");
    set_password(&mut newer, id, Some("newer"));
    newer.known_hosts.push(host_key("new.example"));
    save_all(&mut store, &newer);
    drop(store);
    for (name, content) in old {
        fs::write(dir.path().join(name), content).unwrap();
    }
    (dir, document, newer)
}

fn is_changed_outside(error: &MasterError, file: DataFile) -> bool {
    matches!(error, MasterError::Store(StoreError::ChangedOutside(named)) if *named == file)
}

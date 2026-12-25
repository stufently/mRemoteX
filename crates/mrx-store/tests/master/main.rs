//! Turning the master password on, unlocking, and saving after that.

#[path = "../common/mod.rs"]
mod common;
mod conflict;
mod damaged;
mod refused;
mod saving;
#[cfg(windows)]
mod spelling;
mod turning_on;
mod unlocking;

use std::fs;
use std::path::Path;

use mrx_core::{Command, Document, SavedTab};
use mrx_store::{
    DataFile, MasterError, OpenError, Opened, Part, StoreError, UnlockFailure, VaultDamage, Warning,
};
use tempfile::TempDir;

use common::*;

/// What must not be readable, each in another place.
const HIDDEN: [&str; 7] = [
    "secret-name",
    "secret-host.example",
    "secret-user",
    "secret-login-command",
    "secret-tab.example",
    "secret-key.example",
    "secret-password",
];

/// Every file has a previous copy.
fn save_everything(dir: &Path) -> Document {
    let (mut store, mut document, _) = open(dir);
    let id = server(&mut document, "secret-host.example");
    let name = "secret-name".to_owned();
    run(&mut document, Command::Rename { id, name });
    let mut props = document.tree.get(id).unwrap().own.clone();
    props.user = Some("secret-user".to_owned());
    props.login_command = Some("secret-login-command".to_owned());
    run(&mut document, Command::SetProps { id, props });
    set_password(&mut document, id, Some("another password"));
    save_all(&mut store, &document);
    set_password(&mut document, id, Some("secret-password"));
    document.known_hosts = vec![host_key("secret-key.example")];
    document.session.tabs = vec![SavedTab::Address {
        host: "secret-tab.example".to_owned(),
        port: 22,
        user: "secret-user".to_owned(),
    }];
    save_all(&mut store, &document);
    document
}

fn folder() -> (TempDir, Document) {
    let dir = tempfile::tempdir().unwrap();
    let document = save_everything(dir.path());
    (dir, document)
}

fn vault_folder() -> (TempDir, Document) {
    let (dir, document) = folder();
    turn_on(&mut open(dir.path()).0, &[]).unwrap();
    (dir, document)
}

/// Stopped before the open files were erased.
fn interrupted() -> (TempDir, Document) {
    let (dir, document) = folder();
    let open_files = files(dir.path());
    turn_on(&mut open(dir.path()).0, &[]).unwrap();
    for (name, content) in open_files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    assert_eq!(files(dir.path()).len(), 9);
    (dir, document)
}

fn start(dir: &Path) -> Opened {
    mrx_store::open(dir, home()).unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    files(dir).into_keys().collect()
}

fn assert_nothing_readable(files: &Files) {
    for (name, content) in files {
        for hidden in HIDDEN {
            assert!(!contains(content, hidden.as_bytes()), "{hidden} in {name}");
        }
    }
}

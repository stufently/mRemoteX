//! Opening and saving a real folder.

mod account;
mod appeared;
#[path = "../common/mod.rs"]
mod common;
mod damaged;
mod import;
mod limits;
mod lock;
mod outside;
mod question;
mod recovery;
mod secrets;
#[cfg(windows)]
mod sharing;

use std::fs;

use mrx_core::Document;
use mrx_store::{DataFile, OpenError, Part, StoreError, Warning};
use tempfile::TempDir;

use common::*;

/// A folder where every file has a previous copy, and what is saved there.
fn folder() -> (TempDir, Document) {
    let dir = tempfile::tempdir().unwrap();
    let (mut document, id) = example();
    let (mut store, ..) = open(dir.path());
    save_all(&mut store, &document);
    set_password(&mut document, id, Some("two"));
    document.known_hosts.push(host_key("b.example"));
    document.session.active = Some(0);
    save_all(&mut store, &document);
    (dir, document)
}

#[test]
fn empty_folder_is_a_fresh_start() {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("new").join("folder");
    let (store, document, warnings) = open(&inner);
    assert!(document == Document::default());
    assert_eq!(warnings, []);
    assert!(files(&inner).is_empty());
    drop(store);
    assert!(open(&inner).1 == Document::default());
}

#[test]
fn everything_is_there_after_a_restart() {
    let (dir, document) = folder();
    let names: Vec<_> = files(dir.path()).into_keys().collect();
    let expected = [
        "connections.json",
        "connections.json.bak",
        "known_hosts.json",
        "known_hosts.json.bak",
        "secrets.mrx",
        "secrets.mrx.bak",
        "session.json",
        "session.json.bak",
    ];
    assert_eq!(names, expected);
    let (_, read, warnings) = open(dir.path());
    assert!(read == document);
    assert_eq!(warnings, []);
}

#[test]
fn a_folder_that_cannot_be_used_names_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    fs::write(&file, "").unwrap();
    let error = mrx_store::open(&file, home()).err().unwrap();
    assert!(matches!(error, OpenError::Folder(_)), "{error:?}");
}

/// What an interrupted save has left is gone, and a link is named.
#[test]
fn leftovers_are_removed_at_the_start() {
    let (dir, document) = folder();
    let clean = files(dir.path());
    for name in [
        "connections.json.new",
        "session.json.bak.new",
        "vault.mrx.new",
    ] {
        fs::write(dir.path().join(name), "{").unwrap();
    }
    let outside = tempfile::NamedTempFile::new().unwrap();
    fs::write(outside.path(), "theirs").unwrap();
    fs::hard_link(outside.path(), dir.path().join("secrets.mrx.new")).unwrap();
    let (_, read, warnings) = open(dir.path());
    assert!(read == document);
    assert_eq!(
        warnings,
        [Warning::LinkRemoved("secrets.mrx.new".to_owned())]
    );
    assert_eq!(files(dir.path()), clean);
    assert_eq!(fs::read(outside.path()).unwrap(), b"theirs");
}

/// Its content belongs to somebody else.
#[test]
fn an_unfinished_link_is_never_the_file() {
    let (theirs, _) = folder();
    let dir = tempfile::tempdir().unwrap();
    let (from, to) = (theirs.path(), dir.path());
    fs::hard_link(
        from.join("connections.json"),
        to.join("connections.json.new"),
    )
    .unwrap();
    let (_, read, warnings) = open(to);
    assert!(read == Document::default());
    let link = "connections.json.new".to_owned();
    assert_eq!(warnings, [Warning::LinkRemoved(link)]);
    assert!(files(to).is_empty());
}

/// Somebody keeps the file elsewhere: it is not written there, and this is said.
#[test]
fn a_save_names_the_link_it_replaces() {
    let (dir, document) = folder();
    let elsewhere = dir.path().join("elsewhere");
    let name = dir.path().join("connections.json");
    fs::hard_link(&name, &elsewhere).unwrap();
    let copy = dir.path().join("connections.json.bak");
    fs::hard_link(&copy, dir.path().join("another")).unwrap();
    let before = fs::read(&elsewhere).unwrap();
    let (mut store, mut changed, _) = open(dir.path());
    server(&mut changed, "b.example");
    let warnings = store.save(connections(&changed)).unwrap();
    assert_eq!(
        warnings,
        ["connections.json", "connections.json.bak"]
            .map(|name| Warning::LinkRemoved(name.to_owned()))
    );
    assert_eq!(fs::read(&elsewhere).unwrap(), before);
    assert_eq!(store.save(connections(&document)).unwrap(), []);
}

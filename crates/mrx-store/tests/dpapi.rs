//! The real protection of Windows, with the account that runs the tests. No failure prints
//! a key or a password.
#![cfg(windows)]

mod common;

use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use mrx_core::SavedTab;
use mrx_store::{Dpapi, KeyProtector, ProtectError};

use common::*;

const KEY: [u8; 32] = *b"0123456789abcdefghijklmnopqrstuv";
/// The folder for the second process.
const FOLDER: &str = "MRX_TEST_FOLDER";

#[test]
fn dpapi_round_trip() {
    let blob = Dpapi.protect(&KEY).unwrap();
    assert!(!contains(&blob, &KEY), "the key can be read");
    assert!(!contains(&blob, &KEY[..8]), "a part of the key can be read");
    assert!(blob != Dpapi.protect(&KEY).unwrap(), "twice the same");
    assert!(*Dpapi.unprotect(&blob).unwrap() == KEY, "another key");
}

/// Which code Windows gives is not fixed, and it can also succeed with something else.
#[test]
fn changed_blob_never_gives_the_key() {
    let mut blob = Dpapi.protect(&KEY).unwrap();
    for place in 0..blob.len() {
        blob[place] ^= 0xff;
        match Dpapi.unprotect(&blob) {
            Ok(key) => assert!(*key != KEY, "byte {place} does not matter"),
            Err(error) => assert!(matches!(error, ProtectError::Refused { .. }), "{error}"),
        }
        blob[place] ^= 0xff;
    }
    assert!(*Dpapi.unprotect(&blob).unwrap() == KEY, "another key");
}

#[test]
fn something_else_is_refused_with_a_code() {
    for blob in [&b""[..], b"not from Windows"] {
        let error = Dpapi.unprotect(blob).err().unwrap();
        let ProtectError::Refused { code } = error else {
            panic!("{error}");
        };
        assert_ne!(code, 0);
    }
}

#[test]
fn store_with_dpapi_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (document, _) = example();
    let (mut store, ..) = ready(mrx_store::open(dir.path(), Arc::new(Dpapi)).unwrap());
    save_all(&mut store, &document);
    drop(store);
    let secrets = &files(dir.path())["secrets.mrx"];
    assert!(!contains(secrets, b"one"), "the password can be read");

    let second = Command::new(env::current_exe().unwrap())
        .args(["--exact", "the_second_process", "--ignored"])
        .env(FOLDER, dir.path())
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&second.stdout);
    assert!(second.status.success(), "{output}");
    assert!(output.contains("1 passed"), "{output}");
}

#[test]
#[ignore = "store_with_dpapi_survives_a_restart starts it"]
fn the_second_process() {
    let Some(dir) = env::var_os(FOLDER).map(PathBuf::from) else {
        return;
    };
    let (_, document, warnings) = ready(mrx_store::open(&dir, Arc::new(Dpapi)).unwrap());
    assert_eq!(warnings, []);
    let [SavedTab::Server(id)] = document.session.tabs[..] else {
        panic!("another session");
    };
    assert!(password(&document, id) == Some("one"), "another password");
}

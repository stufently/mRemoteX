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
/// Long enough to never appear by chance in random bytes.
const PASSWORD: &str = "a password of the DPAPI test";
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

/// Windows does not look at some bytes of the head: the key is the same then. The second
/// half, with the encrypted key and its signature, has no such byte. In our file every
/// changed byte is noticed earlier, by the checksum. Which code Windows gives is not fixed,
/// and it can also succeed with something else.
#[test]
fn a_changed_blob_is_refused_or_harmless() {
    let mut blob = Dpapi.protect(&KEY).unwrap();
    let mut ignored = Vec::new();
    for place in 0..blob.len() {
        blob[place] ^= 0xff;
        match Dpapi.unprotect(&blob) {
            Ok(key) if *key == KEY => ignored.push(place),
            Ok(_) => {}
            Err(error) => assert!(matches!(error, ProtectError::Refused { .. }), "{error}"),
        }
        blob[place] ^= 0xff;
    }
    let half = blob.len() / 2;
    assert!(ignored.iter().all(|place| *place < half), "{ignored:?}");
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
    let (mut document, id) = example();
    set_password(&mut document, id, Some(PASSWORD));
    let (mut store, ..) = ready(mrx_store::open(dir.path(), Arc::new(Dpapi)).unwrap());
    save_all(&mut store, &document);
    drop(store);
    let secrets = &files(dir.path())["secrets.mrx"];
    assert!(
        !contains(secrets, PASSWORD.as_bytes()),
        "the password can be read"
    );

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
    assert!(
        password(&document, id) == Some(PASSWORD),
        "another password"
    );
}

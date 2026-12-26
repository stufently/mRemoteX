//! The list that a start of the program gets.

use std::sync::Arc;

use mrx_core::HostRecord;
use mrx_ssh::{HostKeyError, HostKeyStatus, HostKeyStore};

use super::common::MemoryFile;
use super::keys::*;

fn new(records: Vec<HostRecord>) -> Result<HostKeyStore, HostKeyError> {
    HostKeyStore::new(records, Arc::new(MemoryFile::default()))
}

/// The first bad record refuses all: the others would look complete.
fn damage(records: Vec<HostRecord>) -> String {
    match new(records) {
        Err(HostKeyError::Damaged(text)) => text,
        Err(error) => panic!("{error:?}"),
        Ok(_) => panic!("accepted"),
    }
}

#[test]
fn a_good_list_is_trusted_and_not_written() {
    let file = Arc::new(MemoryFile::default());
    let records = vec![record("web-01", 22, ED25519), record("::1", 22, RSA)];
    let store = HostKeyStore::new(records, file.clone()).unwrap();
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert_eq!(file.saves(), 0);
}

#[test]
fn a_bad_key_refuses_the_whole_list() {
    let good = record("web-02", 22, RSA);
    for bad in [
        "",
        "ssh-ed25519",
        "ssh-ed25519 AAAA",
        &ED25519.replace("ssh-ed25519 ", "ssh-rsa "),
        &ED25519.replace("AAAA", "AAA"),
        "garbage",
    ] {
        let text = damage(vec![good.clone(), record("web-01", 2222, bad)]);
        assert_eq!(text, "it has no valid key for web-01, port 2222", "{bad:?}");
    }
}

#[test]
fn a_host_with_two_records_refuses_the_whole_list() {
    let first = record("web-01", 22, ED25519);
    // The same key too: nobody knows which record somebody wants to edit.
    for again in [
        record("web-01", 22, OTHER_ED25519),
        record("WEB-01", 22, OTHER_ED25519),
        record("web-01", 22, ED25519),
    ] {
        let expected = format!("it has more than one key for {}, port 22", again.host);
        assert_eq!(damage(vec![first.clone(), again]), expected);
    }
    let ipv6 = damage(vec![record("::1", 22, RSA), record("[0:0::1]", 22, RSA)]);
    assert!(ipv6.contains("[0:0::1]"), "{ipv6}");
}

#[test]
fn the_error_is_safe_to_show() {
    let host = format!("web\x1b[2J{}", "x".repeat(1000));
    let text = damage(vec![record(&host, 22, "hunter2")]);
    assert!(!text.contains('\x1b') && text.len() < 400, "{text:?}");
    assert!(!text.contains("hunter2"), "{text}");
}

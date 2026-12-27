//! The host key store: what it trusts, what it refuses and what it saves.

#[path = "../common/mod.rs"]
mod common;
mod keys;
mod records;
mod replacing;
mod saving;

use common::new_store;
use keys::*;
use mrx_ssh::{HostId, HostKeyError, HostKeyStatus, HostKeyStore, fingerprint};

/// What the next start of the program has.
fn reopen(file: &std::sync::Arc<common::MemoryFile>) -> HostKeyStore {
    HostKeyStore::new(file.content(), file.clone()).expect("a saved list is good")
}

fn assert_changed(result: Result<(), HostKeyError>, expected: &str) {
    match result {
        Err(HostKeyError::Changed { old_fingerprint }) => assert_eq!(old_fingerprint, expected),
        result => panic!("{result:?}"),
    }
}

#[test]
fn unknown_then_trusted_after_reopen() {
    let (file, store) = new_store();
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Unknown);

    store.trust(&web(), &key(ED25519)).unwrap();
    for store in [&*store, &reopen(&file)] {
        assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    }
}

#[test]
fn every_key_type_survives_reopen() {
    let (file, store) = new_store();
    let keys = [ED25519, RSA, ECDSA];
    for (port, openssh) in (1..).zip(keys) {
        let host = HostId::new("web-01", port);
        store.trust(&host, &key(openssh)).unwrap();
    }

    let store = reopen(&file);
    for (port, openssh) in (1..).zip(keys) {
        let status = store.check(&HostId::new("web-01", port), &key(openssh));
        assert_eq!(status, HostKeyStatus::Trusted);
    }
}

#[test]
fn changed_key_is_reported_with_old_fingerprint() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    for store in [&*store, &reopen(&file)] {
        // A key of another type too.
        for other in [OTHER_ED25519, RSA, ECDSA] {
            let status = store.check(&web(), &key(other));
            assert_eq!(status, changed(ED25519_FINGERPRINT));
        }
    }
}

#[test]
fn trust_refuses_to_replace_changed_key() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();

    for other in [OTHER_ED25519, RSA, ECDSA] {
        assert_changed(store.trust(&web(), &key(other)), ED25519_FINGERPRINT);
        let status = store.check(&web(), &key(other));
        assert_eq!(status, changed(ED25519_FINGERPRINT));
    }
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert_eq!(file.saves(), 1);
}

#[test]
fn trusting_a_trusted_key_writes_nothing() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    // Two tabs have asked about the same key.
    store.trust(&web(), &key(ED25519)).unwrap();
    let with_comment = key(&format!("{ED25519} some comment"));
    store.trust(&web(), &with_comment).unwrap();
    assert_eq!(file.saves(), 1);
}

#[test]
fn key_comment_does_not_matter() {
    let (file, store) = new_store();
    let with_comment = key(&format!("{ED25519} some comment"));
    store.trust(&web(), &with_comment).unwrap();

    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert_eq!(file.content(), [record("web-01", 22, ED25519)]);
}

#[test]
fn host_case_and_ipv6_brackets_match() {
    let (file, store) = new_store();
    let upper = HostId::new("Web-01", 22);
    store.trust(&upper, &key(ED25519)).unwrap();
    store.trust(&HostId::new("[::1]", 22), &key(RSA)).unwrap();

    for store in [&*store, &reopen(&file)] {
        assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
        let status = store.check(&HostId::new("::1", 22), &key(RSA));
        assert_eq!(status, HostKeyStatus::Trusted);
    }
    assert_eq!(HostId::new("WEB-01", 22), web());
    // The same address, written in full.
    assert_eq!(
        HostId::new("[2001:DB8:0:0:0:0:0:1]", 22),
        HostId::new("2001:db8::1", 22)
    );
}

#[test]
fn same_host_other_port_is_unknown() {
    let (_file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();

    let other_port = HostId::new("web-01", 2222);
    let status = store.check(&other_port, &key(ED25519));
    assert_eq!(status, HostKeyStatus::Unknown);
    store.trust(&other_port, &key(OTHER_ED25519)).unwrap();
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
}

#[test]
fn fingerprint_matches_ssh_keygen() {
    for (openssh, expected) in [
        (ED25519, ED25519_FINGERPRINT),
        (OTHER_ED25519, OTHER_ED25519_FINGERPRINT),
        (RSA, RSA_FINGERPRINT),
        (ECDSA, ECDSA_FINGERPRINT),
    ] {
        assert_eq!(fingerprint(&key(openssh)), expected);
    }
}

#[test]
fn debug_text_of_a_host_has_no_address() {
    let shown = format!("{:?}", HostId::new("secret.example", 22));
    assert_eq!(shown, "HostId");
}

#[test]
fn store_can_be_shared_between_tasks() {
    fn shared<T: Send + Sync + 'static>() {}
    shared::<HostKeyStore>();
}

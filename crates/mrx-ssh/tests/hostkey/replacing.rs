//! Replacing a key, which only a person does.

use mrx_ssh::{HostId, HostKeyError, HostKeyStatus, SaveKeysError};

use super::common::new_store;
use super::keys::*;
use super::{assert_changed, reopen};

fn assert_not_shown(result: Result<(), HostKeyError>) {
    assert!(matches!(result, Err(HostKeyError::NotShown)), "{result:?}");
}

#[test]
fn a_shown_key_replaces_the_old_one() {
    let (file, store) = new_store();
    let other_host = HostId::new("web-02", 22);
    store.trust(&other_host, &key(RSA)).unwrap();
    store.trust(&web(), &key(ED25519)).unwrap();
    store.check(&web(), &key(&format!("{OTHER_ED25519} comment")));

    let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    store.replace(&web(), old, new).unwrap();
    for store in [&*store, &reopen(&file)] {
        let status = store.check(&web(), &key(OTHER_ED25519));
        assert_eq!(status, HostKeyStatus::Trusted);
        assert_eq!(store.check(&web(), &key(ED25519)), changed(new));
        let status = store.check(&other_host, &key(RSA));
        assert_eq!(status, HostKeyStatus::Trusted);
    }
    // The same command again, from another tab with the old message.
    assert_changed(store.replace(&web(), old, new), new);
}

#[test]
fn replace_needs_both_fingerprints() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    store.check(&web(), &key(OTHER_ED25519));
    let new = OTHER_ED25519_FINGERPRINT;
    for old in [RSA_FINGERPRINT, new, ""] {
        assert_changed(store.replace(&web(), old, new), ED25519_FINGERPRINT);
    }
    for new in [RSA_FINGERPRINT, ED25519_FINGERPRINT, ""] {
        assert_not_shown(store.replace(&web(), ED25519_FINGERPRINT, new));
    }

    // While the user reads the question, the server shows a third key.
    store.check(&web(), &key(RSA));
    assert_not_shown(store.replace(&web(), ED25519_FINGERPRINT, new));
    assert_eq!(file.saves(), 1);
    assert_eq!(file.content(), [record("web-01", 22, ED25519)]);
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    let status = store.check(&web(), &key(OTHER_ED25519));
    assert_eq!(status, changed(ED25519_FINGERPRINT));
}

/// The other key can have come from somebody in between.
#[test]
fn a_trusted_key_that_is_shown_again_ends_the_offer() {
    let (file, store) = new_store();
    let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    let other_host = HostId::new("web-02", 22);
    for host in [&web(), &other_host] {
        store.trust(host, &key(ED25519)).unwrap();
        store.check(host, &key(OTHER_ED25519));
    }
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert_not_shown(store.replace(&web(), old, new));
    assert_eq!(file.saves(), 2);
    // It was not this server.
    store.replace(&other_host, old, new).unwrap();
}

#[test]
fn replace_without_a_refused_connection_is_refused() {
    let (file, store) = new_store();
    let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    // An unknown host has no key to replace, also after a question about it.
    store.check(&web(), &key(OTHER_ED25519));
    assert_not_shown(store.replace(&web(), old, new));

    store.trust(&web(), &key(ED25519)).unwrap();
    assert_not_shown(store.replace(&web(), old, new));
    // Another host has shown it.
    let other_host = HostId::new("web-02", 22);
    store.trust(&other_host, &key(ED25519)).unwrap();
    store.check(&other_host, &key(OTHER_ED25519));
    assert_not_shown(store.replace(&web(), old, new));
    assert_eq!(file.saves(), 2);

    // A new start has forgotten what was refused.
    let store = reopen(&file);
    assert_not_shown(store.replace(&other_host, old, new));
}

/// The key came while another tab was asking about it.
#[test]
fn a_key_that_trust_refuses_can_replace_too() {
    let (_file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    let refused = store.trust(&web(), &key(OTHER_ED25519));
    assert_changed(refused, ED25519_FINGERPRINT);
    let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    store.replace(&web(), old, new).unwrap();
}

#[test]
fn not_saved_means_not_replaced() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    store.check(&web(), &key(OTHER_ED25519));
    let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    let full = || SaveKeysError::Failed("the disk is full".to_owned());
    for late in [false, true] {
        if late {
            file.next_fails_late(full());
        } else {
            file.next_fails(full());
        }
        let result = store.replace(&web(), old, new);
        assert!(
            matches!(&result, Err(HostKeyError::NotSaved(reason)) if reason == "the disk is full"),
            "{result:?}"
        );
        assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
        assert_eq!(store.check(&web(), &key(OTHER_ED25519)), changed(old));
    }
    // It can be tried again.
    store.replace(&web(), old, new).unwrap();
}

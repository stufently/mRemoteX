//! The list is saved before it is used, and only whole.

use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use mrx_ssh::{HostId, HostKeyError, HostKeyStatus, SaveKeysError};

use super::common::new_store;
use super::keys::*;
use super::reopen;

#[test]
fn not_saved_means_not_trusted() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    let new_host = HostId::new("web-02", 22);
    let full = || SaveKeysError::Failed("the disk is full".to_owned());
    for late in [false, true] {
        if late {
            file.next_fails_late(full());
        } else {
            file.next_fails(full());
        }
        let result = store.trust(&new_host, &key(RSA));
        assert!(
            matches!(&result, Err(HostKeyError::NotSaved(reason)) if reason == "the disk is full"),
            "{result:?}"
        );
        assert_eq!(store.check(&new_host, &key(RSA)), HostKeyStatus::Unknown);
        assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    }
    // The next list has only what is in use, also if the last one was there after all.
    store.trust(&HostId::new("web-03", 22), &key(RSA)).unwrap();
    let expected = [record("web-01", 22, ED25519), record("web-03", 22, RSA)];
    assert_eq!(file.content(), expected);
}

#[test]
fn a_key_is_not_in_use_while_the_disk_works() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    store.check(&web(), &key(OTHER_ED25519));
    let new_host = HostId::new("web-02", 22);
    let as_before = || {
        let status = store.check(&web(), &key(ED25519));
        assert_eq!(status, HostKeyStatus::Trusted);
        assert_eq!(store.check(&new_host, &key(RSA)), HostKeyStatus::Unknown);
    };

    let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    let replace = || store.replace(&web(), old, new);
    let trust = || store.trust(&new_host, &key(RSA));
    let go_on = file.next_hangs();
    thread::scope(|scope| {
        let trusting = scope.spawn(trust);
        file.wait_until_it_hangs();
        as_before();
        drop(go_on);
        trusting.join().unwrap().unwrap();
    });
    // The trusted key was shown after it.
    store.check(&web(), &key(OTHER_ED25519));
    let go_on = file.next_hangs();
    thread::scope(|scope| {
        let replacing = scope.spawn(replace);
        file.wait_until_it_hangs();
        let status = store.check(&web(), &key(ED25519));
        assert_eq!(status, HostKeyStatus::Trusted);
        drop(go_on);
        replacing.join().unwrap().unwrap();
    });
}

#[test]
fn outside_change_is_a_conflict() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    store.check(&web(), &key(OTHER_ED25519));

    file.next_fails(SaveKeysError::ChangedOutside);
    let new_host = HostId::new("web-02", 22);
    let result = store.trust(&new_host, &key(RSA));
    assert!(matches!(result, Err(HostKeyError::Conflict)), "{result:?}");
    assert_eq!(store.check(&new_host, &key(RSA)), HostKeyStatus::Unknown);

    file.next_fails(SaveKeysError::ChangedOutside);
    let result = store.replace(&web(), ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
    assert!(matches!(result, Err(HostKeyError::Conflict)), "{result:?}");
    let status = store.check(&web(), &key(OTHER_ED25519));
    assert_eq!(status, changed(ED25519_FINGERPRINT));
    assert_eq!(file.saves(), 1);
}

#[test]
fn key_that_cannot_be_read_back_is_refused() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    let odd = key_that_does_not_read_back();
    let new_host = HostId::new("web-02", 22);
    let result = store.trust(&new_host, &odd);
    assert!(
        matches!(result, Err(HostKeyError::UnsupportedKey)),
        "{result:?}"
    );
    assert_eq!(store.check(&new_host, &odd), HostKeyStatus::Unknown);
    assert_eq!(file.saves(), 1);
}

#[test]
fn tabs_trust_different_hosts_at_once() {
    let (file, store) = new_store();
    let tabs = 8;
    let start = Barrier::new(usize::from(tabs));
    thread::scope(|scope| {
        for port in 1..=tabs {
            let (store, start) = (&store, &start);
            scope.spawn(move || {
                start.wait();
                let host = HostId::new("web-01", port);
                store.trust(&host, &key(ED25519)).unwrap();
            });
        }
    });

    let store = reopen(&file);
    for port in 1..=tabs {
        let status = store.check(&HostId::new("web-01", port), &key(ED25519));
        assert_eq!(status, HostKeyStatus::Trusted);
    }
}

#[test]
fn only_one_of_two_different_keys_wins() {
    for round in 0..50 {
        let (file, store) = new_store();
        let start = Barrier::new(2);
        let saved = thread::scope(|scope| {
            let tabs = [ED25519, OTHER_ED25519].map(|openssh| {
                let (store, start) = (&store, &start);
                scope.spawn(move || {
                    start.wait();
                    store.trust(&web(), &key(openssh)).is_ok()
                })
            });
            tabs.map(|tab| tab.join().unwrap())
        });
        let next_start = reopen(&file);
        let kept = [ED25519, OTHER_ED25519]
            .map(|openssh| next_start.check(&web(), &key(openssh)) == HostKeyStatus::Trusted);
        assert_eq!(saved, kept, "round {round}");
        assert_ne!(saved[0], saved[1], "round {round}");
    }
}

/// A list that was made before the replacement would bring the old key back.
#[test]
fn a_new_host_does_not_undo_a_replacement() {
    let (file, store) = new_store();
    store.trust(&web(), &key(ED25519)).unwrap();
    store.check(&web(), &key(OTHER_ED25519));
    let new_host = HostId::new("web-02", 22);
    let go_on = file.next_hangs();
    thread::scope(|scope| {
        let trusting = scope.spawn(|| store.trust(&new_host, &key(RSA)));
        file.wait_until_it_hangs();
        let (old, new) = (ED25519_FINGERPRINT, OTHER_ED25519_FINGERPRINT);
        let replacing = scope.spawn(|| store.replace(&web(), old, new));
        thread::sleep(Duration::from_millis(100));
        assert!(!replacing.is_finished(), "it has to wait for its turn");
        drop(go_on);
        trusting.join().unwrap().unwrap();
        replacing.join().unwrap().unwrap();
    });
    let expected = [
        record("web-01", 22, OTHER_ED25519),
        record("web-02", 22, RSA),
    ];
    assert_eq!(file.content(), expected);
}

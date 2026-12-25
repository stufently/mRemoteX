//! Passwords that this account cannot read, or cannot save.

use super::*;
use std::sync::Arc;

use mrx_core::SecretKind;
use mrx_store::{KeyProtector, NoProtector, ProtectError};

#[test]
fn another_account_keeps_the_tree_and_the_secrets_file() {
    let accounts: [Arc<dyn KeyProtector>; 4] = [
        Arc::new(FakeProtector("work")),
        Arc::new(WrongKey(32)),
        Arc::new(WrongKey(5)),
        Arc::new(NoProtector),
    ];
    for account in accounts {
        let (dir, document) = folder();
        let id = document.tree.children(None)[0];
        let secrets = files(dir.path())["secrets.mrx"].clone();
        let opened = mrx_store::open(dir.path(), account).unwrap();
        let (mut store, mut moved, warnings) = ready(opened);
        assert_eq!(warnings, [Warning::SecretsUnreadable]);
        assert!(moved.tree == document.tree);
        assert_eq!(password(&moved, id), None);

        server(&mut moved, "b.example");
        store.save(connections(&moved)).unwrap();
        assert_eq!(files(dir.path())["secrets.mrx"], secrets);

        let before = files(dir.path());
        let mut with_new = moved.clone();
        set_password(&mut with_new, id, Some("three"));
        let error = store.save(connections(&with_new)).unwrap_err();
        assert!(matches!(error, StoreError::SecretsUnreadable), "{error:?}");
        assert_eq!(files(dir.path()), before);
        drop(store);

        // Back at home, the password is still there.
        let (_, back, warnings) = open(dir.path());
        assert_eq!(warnings, []);
        assert!(back.tree == moved.tree);
        assert_eq!(password(&back, id), Some("two"));
    }
}

#[test]
fn new_secrets_leave_the_old_ones() {
    let (dir, document) = folder();
    let id = document.tree.children(None)[0];
    let old = files(dir.path());
    let work: Arc<dyn KeyProtector> = Arc::new(FakeProtector("work"));
    let opened = mrx_store::open(dir.path(), work.clone()).unwrap();
    let (mut store, mut moved, _) = ready(opened);
    store.start_new_secrets().unwrap();
    let mut kept = named(&files(dir.path()), "secrets.mrx.unreadable-");
    let mut expected = vec![old["secrets.mrx"].clone(), old["secrets.mrx.bak"].clone()];
    kept.sort();
    expected.sort();
    assert_eq!(kept, expected);
    assert!(store.start_new_secrets().is_err());

    let other = server(&mut moved, "b.example");
    set_password(&mut moved, other, Some("three"));
    store.save(connections(&moved)).unwrap();
    drop(store);
    let (_, read, warnings) = ready(mrx_store::open(dir.path(), work).unwrap());
    assert_eq!(password(&read, other), Some("three"));
    // The mark stays: the old file can still come back.
    assert_eq!(warnings, [Warning::SecretMissing(id, SecretKind::Password)]);
    let mut kept = named(&files(dir.path()), "secrets.mrx.unreadable-");
    kept.sort();
    assert_eq!(kept, expected);
}

#[test]
fn readable_secrets_are_not_put_away() {
    let (dir, _) = folder();
    let (mut store, ..) = open(dir.path());
    let before = files(dir.path());
    assert!(store.start_new_secrets().is_err());
    assert_eq!(files(dir.path()), before);
}

/// There is no other, open way to keep them.
#[test]
fn without_protection_no_password_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let opened = mrx_store::open(dir.path(), Arc::new(NoProtector)).unwrap();
    let (mut store, mut document, _) = ready(opened);
    let id = server(&mut document, "a.example");
    store.save(connections(&document)).unwrap();
    let before = files(dir.path());
    set_password(&mut document, id, Some("one"));
    let error = store.save(connections(&document)).unwrap_err();
    assert!(
        matches!(error, StoreError::Protect(ProtectError::Unavailable)),
        "{error:?}"
    );
    assert_eq!(files(dir.path()), before);
}

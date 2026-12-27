use super::*;
use mrx_store::{Kdf, KeySlot, read_header};

#[test]
fn old_password_opens_nothing_after_a_change() {
    let (dir, mut document) = vault_folder();
    let path = |name: &str| dir.path().join(name);
    let older = ["vault.mrx.locked-1", "vault.mrx.outside-1", "vault.mrx.v0"];
    for name in older {
        fs::copy(path("vault.mrx"), path(name)).unwrap();
    }
    let mut store = unlocked(dir.path());
    let before = files(dir.path());
    let older = store.extra_files().unwrap().older_password;
    assert_eq!(older.len(), 3);
    for agreed in [&[][..], &older[1..]] {
        let error = change(&mut store, agreed).unwrap_err();
        let expected = names_of(&older[..older.len() - agreed.len()]);
        assert!(
            matches!(&error, MasterError::FilesLeft(names) if *names == expected),
            "{error:?}"
        );
        assert!(files(dir.path()) == before);
    }

    assert_eq!(change(&mut store, &older).unwrap(), []);
    let after = files(dir.path());
    assert!(after.keys().eq(["vault.mrx", "vault.mrx.bak"]));
    for file in after.values() {
        assert!(!opens(file, MASTER) && opens(file, NEW));
    }
    // The store goes on with the new password.
    server(&mut document, "c.example");
    store.save(connections(&document)).unwrap();
    drop(store);
    let (waiting, failure) = locked(start(dir.path()))
        .unlock(&MASTER.into())
        .err()
        .unwrap();
    assert!(matches!(failure, UnlockFailure::WrongPassword));
    let (_, read, warnings) = waiting.unlock(&NEW.into()).ok().unwrap();
    assert!(read == document);
    assert_eq!(warnings, []);
}

/// It would change nothing for anybody who knows the old one. Only somebody who knows it
/// gets this answer.
#[test]
fn the_same_password_is_refused() {
    let (dir, document) = vault_folder();
    let older = "vault.mrx.locked-1";
    fs::copy(dir.path().join("vault.mrx"), dir.path().join(older)).unwrap();
    let mut store = unlocked(dir.path());
    let agreed = shown(&store, &[older]);
    let before = files(dir.path());
    for (password, is_right) in [(MASTER, true), ("wrong password", false)] {
        let (old, new) = (password.into(), password.into());
        let result = store.change_master_password_with(&old, &new, &agreed, Kdf::MIN);
        let error = result.unwrap_err();
        assert_eq!(matches!(error, MasterError::SamePassword), is_right);
        assert_eq!(matches!(error, MasterError::WrongPassword), !is_right);
        assert!(!format!("{error} {error:?}").contains(password));
        assert!(files(dir.path()) == before);
    }
    store.save(connections(&document)).unwrap();
}

#[test]
fn wrong_old_password_changes_nothing() {
    let (dir, mut document) = vault_folder();
    let older = "vault.mrx.locked-1";
    fs::write(dir.path().join(older), "x").unwrap();
    let mut store = unlocked(dir.path());
    let agreed = shown(&store, &[older]);
    let before = files(dir.path());
    let (wrong, new) = ("wrong password".into(), NEW.into());
    let changed = store.change_master_password_with(&wrong, &new, &agreed, Kdf::MIN);
    for error in [changed, store.remove_master_password(&wrong)] {
        assert!(matches!(error, Err(MasterError::WrongPassword)));
        assert!(files(dir.path()) == before);
    }
    server(&mut document, "c.example");
    store.save(connections(&document)).unwrap();
    drop(store);
    assert!(unlock(start(dir.path())).unwrap().1 == document);
}

#[test]
fn a_change_that_cannot_be_made_changes_nothing() {
    let (dir, _) = vault_folder();
    let mut store = unlocked(dir.path());
    let before = files(dir.path());
    let short = store.change_master_password_with(&MASTER.into(), &"7 chars".into(), &[], Kdf::MIN);
    assert!(matches!(short, Err(MasterError::TooShort)));
    assert!(files(dir.path()) == before);

    let theirs = vault_with(b"{}");
    fs::write(dir.path().join("vault.mrx"), &theirs).unwrap();
    let before = files(dir.path());
    for result in [
        change(&mut store, &[]),
        store.remove_master_password(&MASTER.into()),
    ] {
        assert!(is_changed_outside(&result.unwrap_err(), DataFile::Vault));
        assert!(files(dir.path()) == before);
    }

    // Without a master password there is nothing to change.
    let dir = tempfile::tempdir().unwrap();
    let (mut store, ..) = open(dir.path());
    assert!(change(&mut store, &[]).is_err());
    assert!(store.remove_master_password(&MASTER.into()).is_err());
    assert!(files(dir.path()).is_empty());
}

#[test]
fn a_changed_vault_has_the_default_numbers() {
    let (dir, _) = vault_folder();
    let mut store = unlocked(dir.path());
    store
        .change_master_password(&MASTER.into(), &NEW.into(), &[])
        .unwrap();
    for file in files(dir.path()).values() {
        let slot = read_header(file).unwrap().slot().clone();
        assert!(matches!(slot, KeySlot::Argon2id { kdf, .. } if kdf == Kdf::DEFAULT));
    }
}

/// The program stopped before the copy was replaced, or a synchronization brought one.
#[test]
fn a_copy_with_another_password_goes_with_the_next_unlock() {
    let (dir, document) = vault_folder();
    let copy = dir.path().join("vault.mrx.bak");
    let old = fs::read(&copy).unwrap();
    change(&mut unlocked(dir.path()), &[]).unwrap();
    for content in [old.as_slice(), b"damaged"] {
        fs::write(&copy, content).unwrap();
        let waiting = locked(start(dir.path()));
        let before = files(dir.path());
        let (waiting, _) = waiting.unlock(&MASTER.into()).err().unwrap();
        assert!(files(dir.path()) == before);
        let (_, read, warnings) = waiting.unlock(&NEW.into()).ok().unwrap();
        assert!(read == document);
        assert_eq!(warnings, []);
        let after = files(dir.path());
        assert!(after["vault.mrx.bak"] == after["vault.mrx"]);
    }
    // One with the same password is the previous document, and one of a newer program is
    // not ours to judge.
    let mut store = locked(start(dir.path()))
        .unlock(&NEW.into())
        .ok()
        .unwrap()
        .0;
    store.save(connections(&Document::default())).unwrap();
    drop(store);
    let previous = fs::read(&copy).unwrap();
    let newer = b"MRXSTORE\x02\0\0\0 only a newer version knows".to_vec();
    for content in [previous, newer] {
        fs::write(&copy, &content).unwrap();
        locked(start(dir.path())).unlock(&NEW.into()).ok().unwrap();
        assert!(fs::read(&copy).unwrap() == content);
    }
}

#[test]
fn links_to_the_old_vault_are_named() {
    let (dir, _) = vault_folder();
    let outside = tempfile::tempdir_in(dir.path().parent().unwrap()).unwrap();
    for name in ["vault.mrx", "vault.mrx.bak"] {
        fs::hard_link(dir.path().join(name), outside.path().join(name)).unwrap();
    }
    let elsewhere = files(outside.path());
    let mut store = unlocked(dir.path());
    let expected = ["vault.mrx", "vault.mrx.bak"].map(|name| Warning::LinkRemoved(name.to_owned()));
    assert_eq!(change(&mut store, &[]).unwrap(), expected);
    assert!(files(outside.path()) == elsewhere);
}

use super::*;

/// The previous copy of the vault is there, and the open files too.
fn with_copy(content: Option<&[u8]>) -> (TempDir, Document) {
    let (dir, document) = interrupted();
    let path = |name: &str| dir.path().join(name);
    fs::copy(path("vault.mrx"), path("vault.mrx.bak")).unwrap();
    match content {
        Some(content) => fs::write(path("vault.mrx"), content).unwrap(),
        None => fs::remove_file(path("vault.mrx")).unwrap(),
    }
    (dir, document)
}

/// Whole for everybody without the password, but there is no document in it.
fn bad_inside() -> Vec<u8> {
    vault_with(br#"{"version": 1}"#)
}

#[test]
fn damaged_vault_never_opens_the_tree() {
    let long = vec![0; mrx_store::MAX_FILE + 1];
    let states: [(Option<&[u8]>, bool); 4] = [
        (Some(b"damaged"), true),
        (Some(&long), true),
        (None, true),
        (Some(b"damaged"), false),
    ];
    for (content, previous_copy) in states {
        let (dir, document) = with_copy(content);
        let copy = dir.path().join("vault.mrx.bak");
        if !previous_copy {
            fs::write(copy, "damaged, too").unwrap();
        }
        let before = files(dir.path());
        let waiting = locked(start(dir.path()));
        let damage = VaultDamage { previous_copy };
        assert_eq!(waiting.damage(), Some(damage));
        let (waiting, failure) = waiting.unlock(&MASTER.into()).err().unwrap();
        assert!(matches!(failure, UnlockFailure::Damaged(found) if found == damage));
        assert_eq!(waiting.damage(), Some(damage));
        assert!(files(dir.path()) == before);
        if !previous_copy {
            assert!(waiting.use_previous_copy().is_err());
            assert!(files(dir.path()) == before);
            continue;
        }

        // Nothing but the vault moves before the password.
        let waiting = locked(waiting.use_previous_copy().unwrap());
        assert_eq!(waiting.damage(), None);
        let after = files(dir.path());
        let kept = named(&after, "vault.mrx.damaged-");
        assert_eq!(
            kept,
            content.map(<[u8]>::to_vec).into_iter().collect::<Vec<_>>()
        );
        assert_eq!(after["vault.mrx"], before["vault.mrx.bak"]);
        for (name, content) in before.iter().filter(|(name, _)| *name != "vault.mrx") {
            assert_eq!(&after[name], content);
        }
        assert!(waiting.unlock(&MASTER.into()).ok().unwrap().1 == document);
    }
}

/// This shows only when the password is right.
#[test]
fn a_vault_can_be_damaged_inside() {
    for previous_copy in [true, false] {
        let (dir, document) = with_copy(Some(&bad_inside()));
        if !previous_copy {
            fs::remove_file(dir.path().join("vault.mrx.bak")).unwrap();
        }
        let before = files(dir.path());
        let waiting = locked(start(dir.path()));
        assert_eq!(waiting.damage(), None);
        let (waiting, failure) = waiting.unlock(&MASTER.into()).err().unwrap();
        let damage = VaultDamage { previous_copy };
        assert!(matches!(failure, UnlockFailure::Damaged(found) if found == damage));
        assert_eq!(waiting.damage(), Some(damage));
        assert!(files(dir.path()) == before);
        if previous_copy {
            let opened = waiting.use_previous_copy().unwrap();
            assert!(unlock(opened).unwrap().1 == document);
            assert_eq!(named(&files(dir.path()), "vault.mrx.damaged-").len(), 1);
        }
    }
}

/// The synchronization brings a good vault, or takes the copy, while a person thinks.
#[test]
fn a_vault_that_changes_is_looked_at_again() {
    let (dir, mut document) = with_copy(Some(b"damaged"));
    let waiting = locked(start(dir.path()));
    server(&mut document, "b.example");
    let list = read_vault(&files(dir.path())["vault.mrx.bak"]).1;
    let json = mrx_store::vault_to_json(&document, &list).unwrap();
    let repaired = vault_with(&json);
    fs::write(dir.path().join("vault.mrx"), &repaired).unwrap();
    let before = files(dir.path());
    let waiting = locked(waiting.use_previous_copy().unwrap());
    assert!(files(dir.path()) == before);
    assert_eq!(waiting.damage(), None);
    assert!(waiting.unlock(&MASTER.into()).ok().unwrap().1 == document);

    let (dir, _) = with_copy(None);
    let waiting = locked(start(dir.path()));
    fs::write(dir.path().join("vault.mrx.bak"), "damaged").unwrap();
    let before = files(dir.path());
    let waiting = locked(waiting.use_previous_copy().unwrap());
    assert!(files(dir.path()) == before);
    let previous_copy = false;
    assert_eq!(waiting.damage(), Some(VaultDamage { previous_copy }));
}

/// The open files next to it are old. Only the next start of the program may read them.
#[test]
fn a_vault_that_vanishes_does_not_open_the_tree() {
    let good = files(interrupted().0.path())["vault.mrx"].clone();
    let inside = bad_inside();
    for content in [
        Some(b"damaged".as_slice()),
        None,
        Some(&good),
        Some(&inside),
    ] {
        let (dir, _) = with_copy(content);
        let mut waiting = locked(start(dir.path()));
        if content == Some(&inside) {
            waiting = waiting.unlock(&MASTER.into()).err().unwrap().0;
            assert!(waiting.damage().is_some());
        }
        for name in ["vault.mrx", "vault.mrx.bak"] {
            let _ = fs::remove_file(dir.path().join(name));
        }
        let before = files(dir.path());
        let previous_copy = false;
        let damage = Some(VaultDamage { previous_copy });
        let waiting = locked(waiting.use_previous_copy().unwrap());
        assert_eq!(waiting.damage(), damage);
        let (waiting, failure) = waiting.unlock(&MASTER.into()).err().unwrap();
        assert!(matches!(failure, UnlockFailure::Damaged(found) if Some(found) == damage));
        assert_eq!(waiting.damage(), damage);
        assert!(waiting.use_previous_copy().is_err());
        assert!(files(dir.path()) == before);
    }
}

/// No password opens it, so nobody is asked for one.
#[test]
fn a_vault_with_a_key_of_windows_is_damaged() {
    let slot = mrx_store::KeySlot::Dpapi { blob: vec![1; 40] };
    let key = mrx_store::DataKey::random().unwrap();
    let content = mrx_store::Content::Vault;
    let strange = mrx_store::seal(content, &slot, &key, br#"{"version": 1}"#).unwrap();
    for previous_copy in [true, false] {
        let (dir, _) = with_copy(Some(&strange));
        if !previous_copy {
            fs::write(dir.path().join("vault.mrx.bak"), &strange).unwrap();
        }
        let waiting = locked(start(dir.path()));
        assert_eq!(waiting.damage(), Some(VaultDamage { previous_copy }));
    }
    // The same for a copy that is looked at after the password.
    let (dir, _) = with_copy(Some(&bad_inside()));
    fs::write(dir.path().join("vault.mrx.bak"), &strange).unwrap();
    let failure = unlock(start(dir.path())).err().unwrap();
    let previous_copy = false;
    let damage = VaultDamage { previous_copy };
    assert!(matches!(failure, UnlockFailure::Damaged(found) if found == damage));
}

#[test]
fn without_damage_the_copy_is_not_used() {
    let (dir, document) = vault_folder();
    let (mut store, ..) = unlock(start(dir.path())).unwrap();
    save_all(&mut store, &document);
    drop(store);
    let before = files(dir.path());
    let waiting = locked(start(dir.path()));
    let waiting = locked(waiting.use_previous_copy().unwrap());
    assert!(files(dir.path()) == before);
    assert_eq!(waiting.damage(), None);
}

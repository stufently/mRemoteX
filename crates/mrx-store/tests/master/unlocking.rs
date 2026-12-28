use super::*;

#[test]
fn a_wrong_password_changes_nothing() {
    let (dir, document) = interrupted();
    let before = files(dir.path());
    let mut waiting = locked(start(dir.path()));
    assert_eq!(waiting.damage(), None);
    for wrong in ["", "correct hors", "Correct horse"] {
        let (again, failure) = waiting.unlock(&wrong.into()).err().unwrap();
        assert!(matches!(failure, UnlockFailure::WrongPassword));
        assert!(files(dir.path()) == before);
        waiting = again;
    }
    let error = mrx_store::open(dir.path(), home()).err().unwrap();
    assert!(matches!(error, OpenError::InUse { .. }), "{error:?}");
    assert!(waiting.unlock(&MASTER.into()).ok().unwrap().1 == document);
}

/// The container is known, what is in it is not.
#[test]
fn newer_document_inside_the_vault() {
    let (_, document) = folder();
    let current = mrx_store::vault_to_json(&document, &mrx_store::Sums::new()).unwrap();
    let current = String::from_utf8(current.to_vec()).unwrap();
    let mut newer = vec![(r#"{"version": 2, "future": []}"#.to_owned(), 2)];
    // Each part, also one that a newer program has changed.
    for (part, version) in [
        ("connections", 3),
        ("known_hosts", 2),
        ("session", 3),
        ("secrets", 2),
    ] {
        let start = current.find(&format!("\"{part}\": {{")).unwrap();
        let (before, after) = current.split_at(start);
        let known = format!("\"version\": {}", version - 1);
        let unknown = format!("\"version\": {version}, \"new\": 0");
        newer.push((
            before.to_owned() + &after.replacen(&known, &unknown, 1),
            version,
        ));
    }
    for (json, newer) in newer {
        let (dir, _) = vault_folder();
        let copy = fs::read(dir.path().join("vault.mrx")).unwrap();
        fs::write(dir.path().join("vault.mrx.bak"), copy).unwrap();
        fs::write(dir.path().join("vault.mrx"), vault_with(json.as_bytes())).unwrap();
        fs::write(dir.path().join("connections.json"), "{").unwrap();
        let before = files(dir.path());
        let waiting = locked(start(dir.path()));
        let (waiting, failure) = waiting.unlock(&MASTER.into()).err().unwrap();
        assert!(
            matches!(
                failure,
                UnlockFailure::Newer { file: DataFile::Vault, version } if version == newer
            ),
            "{failure:?}"
        );
        assert_eq!(waiting.damage(), None);
        assert!(files(dir.path()) == before);
    }
}

/// Another computer has saved, or has turned the master password off.
#[test]
fn the_vault_is_read_again_when_the_password_comes() {
    let (dir, mut document) = vault_folder();
    let waiting = locked(start(dir.path()));
    server(&mut document, "b.example");
    let json = mrx_store::vault_to_json(&document, &mrx_store::Sums::new()).unwrap();
    fs::write(dir.path().join("vault.mrx"), vault_with(&json)).unwrap();
    let (mut store, read, _) = waiting.unlock(&MASTER.into()).ok().unwrap();
    assert!(read == document);
    save_all(&mut store, &document);
    drop(store);

    let good = fs::read(dir.path().join("vault.mrx")).unwrap();
    let waiting = locked(start(dir.path()));
    fs::remove_file(dir.path().join("vault.mrx")).unwrap();
    fs::remove_file(dir.path().join("vault.mrx.bak")).unwrap();
    let (waiting, failure) = waiting.unlock(&MASTER.into()).err().unwrap();
    let previous_copy = false;
    let damage = VaultDamage { previous_copy };
    assert!(matches!(failure, UnlockFailure::Damaged(found) if found == damage));
    assert_eq!(waiting.damage(), Some(damage));

    // It is back.
    fs::write(dir.path().join("vault.mrx"), good).unwrap();
    let (waiting, failure) = waiting.unlock(&"wrong".into()).err().unwrap();
    assert!(matches!(failure, UnlockFailure::WrongPassword));
    assert_eq!(waiting.damage(), None);
    assert!(waiting.unlock(&MASTER.into()).ok().unwrap().1 == document);
}

/// The name of a password that is not there, as without a master password.
#[test]
fn errors_name_no_content() {
    let (dir, _) = vault_folder();
    let json = r#"{"version": 1, "secret-password": "secret-password"}"#;
    fs::write(dir.path().join("vault.mrx"), vault_with(json.as_bytes())).unwrap();
    let failure = unlock(start(dir.path())).err().unwrap();
    let text = format!("{failure} {failure:?}");
    assert!(!text.contains("secret") && !text.contains(MASTER), "{text}");
}

use super::*;

fn over(
    waiting: Box<LockedStore>,
    delete: &[String],
) -> Result<Opened, (Box<LockedStore>, MasterError)> {
    waiting.start_over(delete)
}

fn assert_left(error: &MasterError, expected: &[&str]) {
    assert!(
        matches!(error, MasterError::FilesLeft(names) if names == expected),
        "{error:?}"
    );
}

#[test]
fn start_over_keeps_the_locked_file() {
    let (dir, document) = vault_folder();
    let before = files(dir.path());
    let waiting = locked(start(dir.path()));
    assert!(waiting.open_files().unwrap().is_empty());
    let (mut store, read, warnings) = ready(over(waiting, &[]).ok().unwrap());
    assert!(read == Document::default());
    assert_eq!(warnings, []);
    assert!(!store.has_master_password());
    let kept = named(&files(dir.path()), "vault.mrx.locked-");
    assert_eq!(kept.len(), 2);
    assert!(before.values().all(|content| kept.contains(content)));
    assert!(read_vault(&before["vault.mrx"]).0 == document);
    // The new start can be saved, and turned into a vault again.
    let (new, _) = example();
    save_all(&mut store, &new);
    turn_on(&mut store, &[]).unwrap();
    drop(store);
    assert!(unlock(start(dir.path())).unwrap().1 == new);
}

#[test]
fn nothing_is_deleted_without_consent() {
    let (dir, ..) = returned();
    let mut waiting = locked(start(dir.path()));
    let before = files(dir.path());
    let names = waiting.open_files().unwrap();
    let expected: Vec<_> = before
        .keys()
        .filter(|name| !name.starts_with("vault"))
        .collect();
    assert!(names.iter().eq(expected.iter().copied()));
    for agreed in [&[][..], &names[1..]] {
        let left: Vec<_> = names[..names.len() - agreed.len()]
            .iter()
            .map(String::as_str)
            .collect();
        let error;
        (waiting, error) = over(waiting, agreed).err().unwrap();
        assert_left(&error, &left);
        assert!(files(dir.path()) == before);
    }
    let (_, read, _) = ready(over(waiting, &names).ok().unwrap());
    assert!(read == Document::default());
    let after = files(dir.path());
    assert!(
        after
            .keys()
            .all(|name| name.starts_with("vault.mrx.locked-"))
    );
}

/// A person agreed to delete what was there, not what came later.
#[test]
fn consent_is_only_for_what_was_shown() {
    let (dir, ..) = returned();
    let waiting = locked(start(dir.path()));
    let mut names = waiting.open_files().unwrap();
    fs::write(
        dir.path().join("connections.json"),
        r#"{"version": 1, "nodes": []}"#,
    )
    .unwrap();
    fs::write(dir.path().join("session.json.v1"), "older").unwrap();
    let before = files(dir.path());
    names.push("session.json.v1".to_owned());
    let (waiting, error) = over(waiting, &names).err().unwrap();
    assert_left(&error, &["connections.json", "session.json.v1"]);
    assert!(files(dir.path()) == before);
    // The error has shown them.
    assert!(over(waiting, &names).is_ok());

    // Nothing was shown at all.
    let (dir, ..) = returned();
    let before = files(dir.path());
    let (_, error) = over(locked(start(dir.path())), &names).err().unwrap();
    assert!(matches!(error, MasterError::FilesLeft(left) if left.len() == 8));
    assert!(files(dir.path()) == before);
}

/// Only its name could be deleted: the content would stay readable somewhere else.
#[test]
fn a_link_stops_the_new_start() {
    for name in ["session.json", "connections.json.new"] {
        let (dir, ..) = returned();
        let outside = tempfile::tempdir_in(dir.path().parent().unwrap()).unwrap();
        let elsewhere = outside.path().join("elsewhere");
        let link = dir.path().join(name);
        fs::write(&elsewhere, "{").unwrap();
        let _ = fs::remove_file(&link);
        fs::hard_link(&elsewhere, &link).unwrap();
        let before = files(dir.path());
        let waiting = locked(start(dir.path()));
        let names = waiting.open_files().unwrap();
        let (waiting, error) = over(waiting, &names).err().unwrap();
        assert!(
            matches!(&error, MasterError::Store(StoreError::Io(file, _)) if name.starts_with(file.name())),
            "{error:?}"
        );
        assert!(files(dir.path()) == before, "{name}");
        fs::remove_file(link).unwrap();
        assert!(over(waiting, &names).is_ok());
    }
}

/// Every version of the vault can be the one that is wanted when the password is back.
#[test]
fn a_damaged_vault_and_its_copies_are_kept() {
    let (dir, _) = vault_folder();
    let path = |name: &str| dir.path().join(name);
    fs::rename(path("vault.mrx"), path("vault.mrx.new")).unwrap();
    fs::write(path("vault.mrx"), "damaged").unwrap();
    let before = files(dir.path());
    let waiting = locked(start(dir.path()));
    assert!(waiting.damage().is_some());
    let (_, read, _) = ready(over(waiting, &[]).ok().unwrap());
    assert!(read == Document::default());
    let kept = named(&files(dir.path()), "vault.mrx.locked-");
    assert_eq!(kept.len(), 3);
    assert!(before.values().all(|content| kept.contains(content)));

    // Without any vault the open files still need consent.
    let (dir, ..) = returned();
    let waiting = locked(start(dir.path()));
    for name in ["vault.mrx", "vault.mrx.bak"] {
        fs::remove_file(dir.path().join(name)).unwrap();
    }
    let names = waiting.open_files().unwrap();
    let (waiting, error) = over(waiting, &[]).err().unwrap();
    assert!(matches!(&error, MasterError::FilesLeft(left) if *left == names));
    assert!(ready(over(waiting, &names).ok().unwrap()).1 == Document::default());
    assert!(files(dir.path()).is_empty());
}

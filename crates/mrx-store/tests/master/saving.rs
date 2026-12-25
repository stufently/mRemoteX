use super::*;

#[test]
fn after_turning_on_saves_go_to_the_vault() {
    let (dir, mut document) = folder();
    let (mut store, ..) = open(dir.path());
    turn_on(&mut store, &[]).unwrap();
    // In the store that turned it on, and in one that was unlocked.
    for host in ["b.example", "c.example"] {
        let id = server(&mut document, host);
        set_password(&mut document, id, Some(host));
        assert_eq!(store.save(connections(&document)).unwrap(), []);
        document.known_hosts.push(host_key(host));
        let hosts = Part::KnownHosts(document.known_hosts.clone());
        store.save(hosts).unwrap();
        document.session.tabs.push(SavedTab::Server(id));
        store.save(Part::Session(document.session.clone())).unwrap();
        assert_eq!(names(dir.path()), ["vault.mrx", "vault.mrx.bak"]);
        drop(store);
        let (again, read, warnings) = unlock(start(dir.path())).unwrap();
        assert!(read == document);
        assert_eq!(warnings, []);
        store = again;
    }
    let after = files(dir.path());
    assert_nothing_readable(&after);
    // The list has done its work.
    assert!(read_vault(&after["vault.mrx"]).1.is_empty());

    let id = document.tree.children(None)[0];
    let all = document.secrets.clone();
    set_password(&mut document, id, None);
    let tree = document.tree.clone();
    // Whatever the window gives, a password that no server uses is not kept.
    store
        .save(Part::Connections { tree, secrets: all })
        .unwrap();
    let (read, _) = read_vault(&files(dir.path())["vault.mrx"]);
    assert_eq!(read.secrets.iter().count(), 2);
}

#[test]
fn a_vault_changed_outside_stops_the_save() {
    let (dir, mut document) = vault_folder();
    let (mut store, ..) = unlock(start(dir.path())).unwrap();
    save_all(&mut store, &document);
    let mine = files(dir.path())["vault.mrx"].clone();
    server(&mut document, "b.example");
    for theirs in [Some(vault_with(b"{}")), None] {
        let path = dir.path().join("vault.mrx");
        match &theirs {
            Some(theirs) => fs::write(path, theirs).unwrap(),
            None => fs::remove_file(path).unwrap(),
        }
        let before = files(dir.path());
        let error = store.save(connections(&document)).unwrap_err();
        assert!(
            matches!(error, StoreError::ChangedOutside(DataFile::Vault)),
            "{error:?}"
        );
        assert!(files(dir.path()) == before);
        store.keep_mine(DataFile::Vault).unwrap();
        assert_eq!(files(dir.path())["vault.mrx"], mine);
    }
    assert_eq!(named(&files(dir.path()), "vault.mrx.outside-").len(), 1);
    assert_eq!(store.extra_files().unwrap().older_password.len(), 1);
    store.save(connections(&document)).unwrap();
    drop(store);
    assert!(unlock(start(dir.path())).unwrap().1 == document);
}

/// The next start asks about it. Under another name nobody would ask.
#[test]
fn an_open_copy_next_to_the_vault_keeps_its_name() {
    let (dir, _) = vault_folder();
    let (mut store, ..) = unlock(start(dir.path())).unwrap();
    fs::write(dir.path().join("session.json.bak"), "{}").unwrap();
    let before = files(dir.path());
    store.keep_mine(DataFile::Session).unwrap();
    assert!(files(dir.path()) == before);
}

#[test]
fn a_vault_that_would_be_too_large_is_not_written() {
    let (dir, document) = vault_folder();
    let (mut store, ..) = unlock(start(dir.path())).unwrap();
    let before = files(dir.path());
    let hosts = vec![host_key(&"x".repeat(mrx_store::MAX_FILE / 2))];
    let error = store.save(Part::KnownHosts(hosts)).unwrap_err();
    assert!(
        matches!(error, StoreError::TooLarge(DataFile::Vault)),
        "{error:?}"
    );
    assert!(files(dir.path()) == before);
    save_all(&mut store, &document);
}

use super::*;
use mrx_store::connections_to_json;

/// What another computer has written there.
fn foreign_tree() -> Vec<u8> {
    let mut document = Document::default();
    server(&mut document, "foreign.example");
    connections_to_json(&document.tree).unwrap().to_vec()
}

fn assert_changed(result: Result<impl Sized, StoreError>, file: DataFile) {
    let error = result.err().expect("nobody noticed the change");
    assert!(
        matches!(error, StoreError::ChangedOutside(named) if named == file),
        "{error:?}"
    );
}

#[test]
fn outside_change_stops_the_save() {
    let too_long = vec![b' '; mrx_store::MAX_FILE + 1];
    // Changed, emptied, deleted.
    for foreign in [Some(foreign_tree()), Some(too_long), Some(Vec::new()), None] {
        let (dir, old) = folder();
        let (mut store, mut document, _) = open(dir.path());
        let id = old.tree.children(None)[0];
        set_password(&mut document, id, Some("three"));
        let path = dir.path().join("connections.json");
        let mine = fs::read(&path).unwrap();
        match &foreign {
            Some(content) => fs::write(&path, content).unwrap(),
            None => fs::remove_file(&path).unwrap(),
        }
        let before = files(dir.path());
        for _ in 0..2 {
            assert_changed(store.save(connections(&document)), DataFile::Connections);
            assert!(files(dir.path()) == before);
        }

        store.keep_mine(DataFile::Connections).unwrap();
        let foreign: Vec<_> = foreign
            .into_iter()
            .filter(|file| !file.is_empty())
            .collect();
        let after = files(dir.path());
        assert_eq!(after["connections.json"], mine);
        assert_eq!(
            after["connections.json.bak"],
            before["connections.json.bak"]
        );
        assert!(named(&after, "connections.json.outside-") == foreign);

        store.save(connections(&document)).unwrap();
        let after = files(dir.path());
        assert_eq!(after["connections.json.bak"], mine);
        assert!(named(&after, "connections.json.outside-") == foreign);
        drop(store);
        assert!(open(dir.path()).1 == document);
    }
}

/// The passwords and the tree are saved together, so a change of either stops both.
#[test]
fn changed_secrets_stop_the_save_of_the_tree() {
    let (dir, _) = folder();
    let (mut store, mut document, _) = open(dir.path());
    let mine = files(dir.path())["secrets.mrx"].clone();
    fs::write(dir.path().join("secrets.mrx"), vault()).unwrap();
    let before = files(dir.path());
    server(&mut document, "b.example");
    assert_changed(store.save(connections(&document)), DataFile::Secrets);
    assert_eq!(files(dir.path()), before);
    store.save(Part::Session(document.session.clone())).unwrap();
    store.keep_mine(DataFile::Secrets).unwrap();
    assert_eq!(files(dir.path())["secrets.mrx"], mine);
    store.save(connections(&document)).unwrap();
    drop(store);
    assert!(open(dir.path()).1 == document);
}

#[test]
fn a_file_that_appears_is_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, mut document, _) = open(dir.path());
    fs::write(dir.path().join("connections.json"), foreign_tree()).unwrap();
    fs::write(dir.path().join("connections.json.bak"), foreign_tree()).unwrap();
    server(&mut document, "a.example");
    assert_changed(store.save(connections(&document)), DataFile::Connections);
    store.keep_mine(DataFile::Connections).unwrap();
    let after = files(dir.path());
    let kept = named(&after, "connections.json.outside-");
    assert_eq!(
        kept,
        [foreign_tree_like(&kept[0]), foreign_tree_like(&kept[1])]
    );
    assert_eq!(after.len(), 2);
    drop(store);
    // Not "missing": nothing of this program was there.
    let (mut store, empty, _) = open(dir.path());
    assert!(empty == Document::default());
    store.save(connections(&document)).unwrap();
    drop(store);
    assert!(open(dir.path()).1 == document);
}

/// The ids in `foreign_tree` are random.
fn foreign_tree_like(kept: &[u8]) -> Vec<u8> {
    let tree = mrx_store::connections_from_json(kept).unwrap();
    let id = tree.children(None)[0];
    assert_eq!(tree.get(id).unwrap().name, "foreign.example");
    kept.to_vec()
}

#[test]
fn keep_mine_without_a_change_does_nothing() {
    let (dir, _) = folder();
    let (mut store, ..) = open(dir.path());
    let before = files(dir.path());
    for file in [
        DataFile::Connections,
        DataFile::Session,
        DataFile::Secrets,
        DataFile::Vault,
    ] {
        store.keep_mine(file).unwrap();
    }
    assert_eq!(files(dir.path()), before);
}

#[test]
fn revoked_host_key_does_not_come_back() {
    let (dir, _) = folder();
    let (mut store, mut document, _) = open(dir.path());
    let revoked = br#"{"version": 1, "hosts": []}"#;
    fs::write(dir.path().join("known_hosts.json"), revoked).unwrap();
    let before = files(dir.path());
    document.known_hosts.push(host_key("c.example"));
    let part = || Part::KnownHosts(document.known_hosts.clone());
    assert_changed(store.save(part()), DataFile::KnownHosts);
    assert_changed(store.keep_mine(DataFile::KnownHosts), DataFile::KnownHosts);
    assert_changed(store.save(part()), DataFile::KnownHosts);
    assert_eq!(files(dir.path()), before);
    drop(store);
    assert_eq!(open(dir.path()).1.known_hosts, []);
}

#[test]
fn changed_tabs_are_not_overwritten() {
    let (dir, document) = folder();
    let (mut store, ..) = open(dir.path());
    let foreign = br#"{"version": 1, "tabs": [], "active": null, "expanded": []}"#;
    fs::write(dir.path().join("session.json"), foreign).unwrap();
    let part = || Part::Session(document.session.clone());
    assert_changed(store.save(part()), DataFile::Session);
    assert_eq!(files(dir.path())["session.json"], foreign);
    store.keep_mine(DataFile::Session).unwrap();
    store.save(part()).unwrap();
    let kept = named(&files(dir.path()), "session.json.outside-");
    assert_eq!(kept, [foreign.to_vec()]);
}

/// It would hide everything that is saved from now on.
#[test]
fn a_vault_that_appears_stops_every_save() {
    for name in ["vault.mrx", "vault.mrx.bak", "vault.mrx.new"] {
        for content in [vault(), b"MRXSTORE\x02\0\0\0newer".to_vec()] {
            let (dir, document) = folder();
            let (mut store, ..) = open(dir.path());
            fs::write(dir.path().join(name), &content).unwrap();
            let before = files(dir.path());
            assert_changed(store.save(connections(&document)), DataFile::Vault);
            let hosts = Part::KnownHosts(document.known_hosts.clone());
            assert_changed(store.save(hosts), DataFile::Vault);
            let session = Part::Session(document.session.clone());
            assert_changed(store.save(session), DataFile::Vault);
            assert_eq!(files(dir.path()), before);

            store.keep_mine(DataFile::Vault).unwrap();
            assert_eq!(named(&files(dir.path()), "vault.mrx.outside-"), [content]);
            store.save(connections(&document)).unwrap();
            drop(store);
            assert!(open(dir.path()).1 == document);
        }
    }
}

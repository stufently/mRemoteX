use super::*;
use mrx_store::{KeyProtector, NoProtector, ProtectError};
use std::sync::Arc;
use zeroize::Zeroizing;

#[test]
fn round_trip_keeps_everything() {
    let (dir, document) = vault_folder();
    let mut store = unlocked(dir.path());
    change(&mut store, &[]).unwrap();
    assert_eq!(store.remove_master_password(&NEW.into()).unwrap(), []);
    assert!(!store.has_master_password());
    assert!(files(dir.path()).keys().eq(OPEN));
    // In the same store: a save, and once more on and off.
    store.save(connections(&document)).unwrap();
    turn_on(&mut store, &[]).unwrap();
    store.remove_master_password(&MASTER.into()).unwrap();
    let mut changed = document.clone();
    let id = server(&mut changed, "c.example");
    set_password(&mut changed, id, Some("three"));
    drop(store);
    let (mut store, read, warnings) = open(dir.path());
    assert!(read == document);
    assert_eq!(warnings, []);
    save_all(&mut store, &changed);
    drop(store);
    assert!(open(dir.path()).1 == changed);
}

#[test]
fn returned_old_vault_destroys_nothing() {
    for keep in [Keep::OpenFiles, Keep::Vault] {
        let (dir, old, newer) = returned();
        let before = files(dir.path());
        let waiting = conflict(start(dir.path()));
        assert!(files(dir.path()) == before);
        let opened = waiting.resolve(&MASTER.into(), keep).ok().unwrap();
        let (store, read, warnings) = ready(opened);
        assert_eq!(warnings, []);
        let after = files(dir.path());
        let is_vault = |name: &str| name.starts_with("vault.mrx");
        if keep == Keep::OpenFiles {
            assert!(read == newer && !store.has_master_password());
            for (name, content) in &before {
                let place = if is_vault(name) {
                    named(&after, "vault.mrx.outside-")
                } else {
                    vec![after[name].clone()]
                };
                assert!(place.contains(content), "{name}");
            }
            drop(store);
            assert!(open(dir.path()).1 == newer);
        } else {
            assert!(read == old && store.has_master_password());
            for (name, content) in before.iter().filter(|(name, _)| !is_vault(name)) {
                let file = name.trim_end_matches(".bak");
                assert!(!after.contains_key(name));
                assert!(named(&after, &format!("{file}.outside-")).contains(content));
            }
            assert!(after["vault.mrx.bak"] == before["vault.mrx.bak"]);
            drop(store);
            assert!(unlock(start(dir.path())).unwrap().1 == old);
        }
    }
}

/// It is not in the vault, and nobody has asked about it.
#[test]
fn an_open_file_of_somebody_else_stops_it() {
    for name in [
        "connections.json",
        "known_hosts.json.bak",
        "session.json.new",
    ] {
        let (dir, _) = vault_folder();
        let mut store = unlocked(dir.path());
        let theirs = r#"{"version": 1, "nodes": []}"#;
        fs::write(dir.path().join(name), theirs).unwrap();
        let before = files(dir.path());
        let error = store.remove_master_password(&MASTER.into()).unwrap_err();
        assert!(
            matches!(&error, MasterError::Store(StoreError::ChangedOutside(file))
                if name.starts_with(file.name())),
            "{error:?}"
        );
        assert!(files(dir.path()) == before);
        assert!(store.has_master_password());
    }

    // The error names theirs, and not the leftover of ours that comes before it.
    let (dir, mut store, _) = with_leftovers(&["connections.json"]);
    fs::write(dir.path().join("session.json"), "{").unwrap();
    let before = files(dir.path());
    let error = store.remove_master_password(&MASTER.into()).unwrap_err();
    assert!(is_changed_outside(&error, DataFile::Session), "{error:?}");
    assert!(files(dir.path()) == before);
}

/// A new vault, and files that could not be erased when it was made.
fn with_leftovers(names: &[&str]) -> (tempfile::TempDir, Box<Store>, Document) {
    let dir = tempfile::tempdir().unwrap();
    let (document, _) = example();
    let (mut store, ..) = open(dir.path());
    save_all(&mut store, &document);
    let old = files(dir.path());
    turn_on(&mut store, &[]).unwrap();
    for name in names {
        fs::write(dir.path().join(name), &old[*name]).unwrap();
    }
    (dir, store, document)
}

/// One that could not be erased when the password was turned on is ours.
#[test]
fn an_old_leftover_does_not_stop_it() {
    let (dir, mut store, document) = with_leftovers(&["connections.json", "secrets.mrx"]);
    assert_eq!(store.remove_master_password(&MASTER.into()).unwrap(), []);
    assert!(files(dir.path()).keys().eq(OPEN));
    drop(store);
    assert!(open(dir.path()).1 == document);
}

/// Gives a key that nobody can use again.
struct OneWay;

impl KeyProtector for OneWay {
    fn protect(&self, _key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        Ok(vec![1; 40])
    }

    fn unprotect(&self, _blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        Err(ProtectError::Refused { code: 13 })
    }
}

#[test]
fn passwords_that_could_not_be_read_again_stop_it() {
    let protectors: [Arc<dyn KeyProtector>; 2] = [Arc::new(NoProtector), Arc::new(OneWay)];
    for protector in protectors {
        let (dir, mut document) = vault_folder();
        let start = || mrx_store::open(dir.path(), protector.clone()).unwrap();
        let mut store = unlock(start()).unwrap().0;
        store.remove_master_password(&MASTER.into()).unwrap_err();
        let names: Vec<_> = files(dir.path()).into_keys().collect();
        assert_eq!(names, ["vault.mrx", "vault.mrx.bak"]);
        assert!(store.has_master_password());
        server(&mut document, "c.example");
        store.save(connections(&document)).unwrap();

        // Without passwords no key is needed.
        for id in document.tree.children(None).to_vec() {
            set_password(&mut document, id, None);
        }
        store.save(connections(&document)).unwrap();
        store.remove_master_password(&MASTER.into()).unwrap();
        assert!(!files(dir.path()).contains_key("secrets.mrx"));
        drop(store);
        assert!(ready(start()).1 == document);
    }
}

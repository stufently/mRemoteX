//! What stops the switch. The folder stays byte for byte the same.

use super::*;
use std::sync::Arc;

use mrx_store::{MAX_FILE, Store};

fn assert_refused(dir: &Path, store: &mut Store, password: &str) -> MasterError {
    let before = files(dir);
    let kdf = mrx_store::Kdf::MIN;
    let error = store.set_master_password_with(&password.into(), &[], kdf);
    assert!(files(dir) == before);
    error.unwrap_err()
}

#[test]
fn too_much_data_stops_the_switch() {
    let (dir, mut document) = folder();
    let (mut store, ..) = open(dir.path());
    let id = document.tree.children(None)[0];
    let mut props = document.tree.get(id).unwrap().own.clone();
    props.login_command = Some("x".repeat(MAX_FILE / 5 * 3));
    run(&mut document, Command::SetProps { id, props });
    document.known_hosts = vec![host_key(&"x".repeat(MAX_FILE / 4))];
    save_all(&mut store, &document);
    let error = assert_refused(dir.path(), &mut store, MASTER);
    assert!(
        matches!(
            error,
            MasterError::Store(StoreError::TooLarge(DataFile::Vault))
        ),
        "{error:?}"
    );
    assert!(!store.has_master_password());
    save_all(&mut store, &document);
}

#[test]
fn unreadable_secrets_stop_the_switch() {
    let (dir, _) = folder();
    let work = Arc::new(FakeProtector("work"));
    let (mut store, ..) = ready(mrx_store::open(dir.path(), work).unwrap());
    let error = assert_refused(dir.path(), &mut store, MASTER);
    assert!(matches!(error, MasterError::SecretsUnreadable), "{error:?}");
}

/// Characters, not bytes.
#[test]
fn short_password_is_refused() {
    let (dir, document) = folder();
    let (mut store, ..) = open(dir.path());
    for short in ["", "1234567", "пароль7"] {
        let error = assert_refused(dir.path(), &mut store, short);
        assert!(matches!(error, MasterError::TooShort), "{error:?}");
    }
    let password = "пароль 8";
    store
        .set_master_password_with(&password.into(), &[], mrx_store::Kdf::MIN)
        .unwrap();
    drop(store);
    let unlocked = locked(start(dir.path())).unlock(&password.into());
    assert!(unlocked.ok().unwrap().1 == document);
}

#[test]
fn a_change_from_outside_stops_the_switch() {
    for file in [
        DataFile::Connections,
        DataFile::Session,
        DataFile::KnownHosts,
        DataFile::Secrets,
        DataFile::Vault,
    ] {
        let (dir, _) = folder();
        let (mut store, ..) = open(dir.path());
        let content = if file == DataFile::Vault {
            vault()
        } else {
            b"theirs".to_vec()
        };
        fs::write(dir.path().join(file.name()), content).unwrap();
        let error = assert_refused(dir.path(), &mut store, MASTER);
        assert!(
            matches!(error, MasterError::Store(StoreError::ChangedOutside(named)) if named == file),
            "{error:?}"
        );
    }
}

/// This store has never had such a file, so nobody knows what is in it.
#[test]
fn a_copy_without_its_file_stops_the_switch() {
    let json = br#"{"version": 1, "nodes": []}"#;
    let (theirs, _) = folder();
    let theirs = files(theirs.path());
    for file in [
        DataFile::Connections,
        DataFile::Session,
        DataFile::KnownHosts,
        DataFile::Secrets,
    ] {
        for end in [".bak", ".new", ".v1"] {
            let dir = tempfile::tempdir().unwrap();
            let (mut store, ..) = open(dir.path());
            let name = format!("{}{end}", file.name());
            fs::write(dir.path().join(&name), &theirs[file.name()]).unwrap();
            let error = assert_refused(dir.path(), &mut store, MASTER);
            assert!(
                matches!(error, MasterError::Store(StoreError::ChangedOutside(named)) if named == file),
                "{name}: {error:?}"
            );
            if file == DataFile::KnownHosts {
                assert!(store.keep_mine(file).is_err());
                continue;
            }
            // The answer puts it away, and then it is a file to agree about.
            store.keep_mine(file).unwrap();
            let start = format!("{}.outside-", file.name());
            assert_eq!(
                named(&files(dir.path()), &start),
                [theirs[file.name()].clone()]
            );
            let extra = store.extra_files().unwrap();
            assert_eq!(extra.readable.len() + extra.encrypted.len(), 1);
            turn_on(&mut store, &extra.readable).unwrap();
        }
    }
    // The file itself is not enough: each one counts for its own copies.
    let dir = tempfile::tempdir().unwrap();
    let (mut store, document, _) = open(dir.path());
    store.save(connections(&document)).unwrap();
    fs::write(dir.path().join("session.json.bak"), json).unwrap();
    let error = assert_refused(dir.path(), &mut store, MASTER);
    assert!(matches!(
        error,
        MasterError::Store(StoreError::ChangedOutside(DataFile::Session))
    ));
}

/// Its sum would not be known, so nobody could tell later whether it may go.
#[test]
fn a_copy_that_is_too_long_stops_the_switch() {
    let (dir, _) = folder();
    let copy = fs::File::create(dir.path().join("session.json.bak")).unwrap();
    copy.set_len(MAX_FILE as u64 + 1).unwrap();
    let (mut store, ..) = open(dir.path());
    let error = assert_refused(dir.path(), &mut store, MASTER);
    assert!(
        matches!(
            &error,
            MasterError::Store(StoreError::Io(DataFile::Session, _))
        ),
        "{error:?}"
    );
}

#[test]
fn it_is_turned_on_only_once() {
    let (dir, document) = vault_folder();
    let (mut store, ..) = unlock(start(dir.path())).unwrap();
    assert!(store.has_master_password());
    assert_refused(dir.path(), &mut store, "another password");
    save_all(&mut store, &document);
}

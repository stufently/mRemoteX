use super::*;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use mrx_core::SecretKind;
use mrx_store::{Content, DataKey, KeyProtector, KeySlot, seal};

const PASSWORD: &str = "hunter2-Щука";

fn contains(content: &[u8], part: &[u8]) -> bool {
    content.windows(part.len()).any(|window| window == part)
}

/// At every step on the disk, so also in the temporary files.
#[test]
fn nothing_open_has_a_secret() {
    use mrx_store::{Disk, FailingDisk, open_on};
    use std::sync::Mutex;

    let utf16: Vec<u8> = PASSWORD.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut hidden = vec![PASSWORD.as_bytes().to_vec(), utf16];
    // base64 depends on where the text starts. The first and last characters also carry
    // bits of the neighbors.
    for start in 0..3 {
        let mut text = vec![b' '; start];
        text.extend(PASSWORD.as_bytes());
        let encoded = STANDARD_NO_PAD.encode(text);
        hidden.push(encoded.as_bytes()[4..encoded.len() - 2].to_vec());
    }
    assert!(contains(STANDARD.encode(PASSWORD).as_bytes(), &hidden[2]));

    let save = |stop| {
        let disk = Arc::new(Mutex::new(FailingDisk::new::<String>([]).stop_after(stop)));
        let own: Box<dyn Disk> = Box::new(disk.clone());
        if let Ok(opened) = open_on(own, home()) {
            let (mut store, mut document, _) = ready(opened);
            let id = server(&mut document, "a.example");
            for host in ["b.example", "c.example", "d.example"] {
                set_password(&mut document, id, Some(PASSWORD));
                set_host(&mut document, id, host);
                document.known_hosts.push(host_key(host));
                let _ = store.save(connections(&document));
                let _ = store.save(Part::KnownHosts(document.known_hosts.clone()));
                let _ = store.save(Part::Session(document.session.clone()));
            }
        }
        disk.lock().unwrap().clone()
    };
    let operations = save(usize::MAX).operations();
    assert!(operations > 40);
    let mut seen = 0;
    for stop in 0..=operations {
        for (name, content) in save(stop).files() {
            seen += usize::from(name == "secrets.mrx.bak" || name == "secrets.mrx.new");
            for hidden in &hidden {
                assert!(!contains(&content, hidden), "{name} after {stop}");
            }
        }
    }
    assert!(seen > 10);
}

#[test]
fn saved_mark_without_a_secret_asks() {
    let (dir, mut document) = folder();
    let id = document.tree.children(None)[0];
    let other = server(&mut document, "b.example");
    set_password(&mut document, other, Some("other"));
    let kind = SecretKind::Passphrase;
    let value = Some("phrase".into());
    run(
        &mut document,
        mrx_core::Command::SetSecret {
            id: other,
            kind,
            value,
        },
    );
    let (mut store, ..) = open(dir.path());
    store.save(connections(&document)).unwrap();
    drop(store);
    // The copy is older than the second server.
    let copy = fs::read(dir.path().join("secrets.mrx.bak")).unwrap();
    fs::write(dir.path().join("secrets.mrx"), copy).unwrap();
    let (_, read, warnings) = open(dir.path());
    assert_eq!(
        warnings,
        [
            Warning::SecretMissing(other, SecretKind::Password),
            Warning::SecretMissing(other, SecretKind::Passphrase),
        ]
    );
    assert_eq!(password(&read, other), None);
    assert_eq!(password(&read, id), Some("two"));
}

/// The system is asked to protect a key once, and not at every save.
#[test]
fn the_key_stays_the_same() {
    let slot = |file: &[u8]| mrx_store::read_header(file).unwrap().slot().clone();
    let (dir, _) = folder();
    let files = files(dir.path());
    assert!(slot(&files["secrets.mrx"]) == slot(&files["secrets.mrx.bak"]));
    assert!(files["secrets.mrx"] != files["secrets.mrx.bak"]);
}

/// Unused passwords go with the next save, and the previous copy of the tree has its own.
#[test]
fn removed_passwords_leave_the_file() {
    let (dir, mut document) = folder();
    let id = document.tree.children(None)[0];
    let (mut store, ..) = open(dir.path());
    set_password(&mut document, id, None);
    store.save(connections(&document)).unwrap();
    let with_old = files(dir.path())["secrets.mrx"].clone();
    drop(store);

    fs::rename(
        dir.path().join("connections.json"),
        dir.path().join("connections.json.today"),
    )
    .unwrap();
    let missing = recovery(mrx_store::open(dir.path(), home()).unwrap());
    let (store, previous, warnings) = ready(missing.use_previous_copy().unwrap());
    assert_eq!(password(&previous, id), Some("two"));
    assert_eq!(warnings, []);
    drop(store);
    fs::rename(
        dir.path().join("connections.json.today"),
        dir.path().join("connections.json"),
    )
    .unwrap();

    let (mut store, document, _) = open(dir.path());
    // Not even the window gets a password that no server uses.
    assert_eq!(document.secrets.iter().count(), 0);
    store.save(connections(&document)).unwrap();
    assert!(files(dir.path())["secrets.mrx"].len() < with_old.len());
}

#[test]
fn a_newer_list_of_passwords_is_not_touched() {
    let (dir, _) = folder();
    let key = DataKey::random().unwrap();
    let blob = FakeProtector("home").protect(key.expose()).unwrap();
    let slot = KeySlot::Dpapi { blob };
    let sealed = seal(Content::Secrets, &slot, &key, br#"{"version": 2}"#).unwrap();
    fs::write(dir.path().join("secrets.mrx"), sealed).unwrap();
    let before = files(dir.path());
    let error = mrx_store::open(dir.path(), home()).err().unwrap();
    let file = DataFile::Secrets;
    assert!(matches!(error, OpenError::Newer { file: named, version: 2 } if named == file));
    assert_eq!(files(dir.path()), before);
}

use super::*;
use mrx_core::Document;
use mrx_store::{Sums, vault_from_json, vault_to_json};

fn document() -> Document {
    let secret = (secret_id(1001), SecretString::from("a \"quoted\" \\ Щука"));
    Document {
        tree: tree(nested(MAX_DEPTH)).unwrap(),
        secrets: [secret].into_iter().collect(),
        known_hosts: vec![HostRecord {
            host: "web-01".to_owned(),
            port: 22,
            key: "ssh-ed25519 AAAA".to_owned(),
        }],
        session: SessionState {
            tabs: vec![SavedTab::Local("pwsh".to_owned())],
            active: Some(0),
            expanded: vec![node_id(1)],
            ..SessionState::default()
        },
    }
}

/// With a tree of the full depth: the vault is two levels more.
#[test]
fn everything_in_a_vault_is_read_back() {
    let sums: Sums = [("connections.json".to_owned(), [7; 32])].into();
    for (document, sums) in [(document(), sums), (Document::default(), Sums::new())] {
        let json = vault_to_json(&document, &sums).unwrap();
        // It never grew, so it left no copy.
        assert_eq!(json.len(), json.capacity());
        let (read, read_sums) = vault_from_json(&json).unwrap();
        assert!(read == document);
        assert_eq!(read_sums, sums);
    }
}

#[test]
fn a_strange_vault_is_damaged() {
    let json = vault_to_json(&document(), &Sums::new()).unwrap();
    let good: Value = serde_json::from_slice(&json).unwrap();
    let read = |file: &Value| vault_from_json(file.to_string().as_bytes()).err();
    assert_eq!(read(&good), None);
    let parts = ["connections", "known_hosts", "session", "secrets"];
    for part in parts.into_iter().chain(["open_files", "version"]) {
        let mut less = good.clone();
        less.as_object_mut().unwrap().remove(part);
        assert!(matches!(read(&less), Some(FileError::Damaged(_))), "{part}");
    }
    for part in parts {
        for (version, expected) in [
            (0, FileError::Damaged(Place::Version)),
            (3, FileError::Newer { version: 3 }),
        ] {
            let mut other = good.clone();
            other[part]["version"] = json!(version);
            other[part]["more"] = json!(1);
            assert_eq!(read(&other), Some(expected), "{part}");
        }
        let mut more = good.clone();
        more[part]["more"] = json!(1);
        assert!(matches!(read(&more), Some(FileError::Damaged(_))), "{part}");
    }
    for sum in ["", "AAAA", "not base64!"] {
        let mut other = good.clone();
        other["open_files"] = json!({"connections.json": sum});
        assert_eq!(read(&other), Some(FileError::Damaged(Place::OpenFiles)));
    }
    let mut more = good;
    more["more"] = json!(1);
    assert!(matches!(read(&more), Some(FileError::Damaged(_))));
}

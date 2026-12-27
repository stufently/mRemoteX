//! The JSON files: what is written is read back, and nothing strange is.

mod secrets;
mod tree;
mod vault;
mod version;

use mrx_core::{
    AuthKind, HostRecord, MAX_DEPTH, NodeId, NodeKind, SavedTab, SecretId, SecretSource, Secrets,
    SessionState, Tree,
};
use mrx_store::{
    FileError, Place, connections_from_json, connections_to_json, known_hosts_from_json,
    known_hosts_to_json, secrets_from_json, secrets_to_json, session_from_json, session_to_json,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};

fn uuid(number: usize) -> String {
    format!("00000000-0000-4000-8000-{number:012}")
}

fn node_id(number: usize) -> NodeId {
    serde_json::from_value(uuid(number).into()).unwrap()
}

fn secret_id(number: usize) -> SecretId {
    serde_json::from_value(uuid(number).into()).unwrap()
}

fn tree(nodes: Value) -> Result<Tree, FileError> {
    let file = json!({"version": 2, "nodes": nodes});
    connections_from_json(file.to_string().as_bytes())
}

/// Every setting there is.
fn all_settings(secret: usize) -> Value {
    json!({
        "port": 2222,
        "user": "admin",
        "auth": "key_file",
        "key_files": ["C:\\keys\\id", "/keys/ключ"],
        "password": "ask",
        "passphrase": {"saved": uuid(secret)},
        "login_command": "tmux a \"x\"",
        "keepalive_secs": 0,
    })
}

/// Folders in folders, with a server in the last one.
fn nested(levels: usize) -> Value {
    let own = all_settings(1000);
    let mut node =
        json!({"id": uuid(levels), "type": "ssh", "name": "web", "host": "192.0.2.10", "own": own});
    for level in (1..levels).rev() {
        let own = all_settings(1000 + level);
        node = json!({"id": uuid(level), "type": "folder", "name": "f", "own": own, "children": [node]});
    }
    json!([node])
}

#[test]
fn json_error_hides_the_value() {
    let json = br#"{"version": 1, "nodes": [
        {"id": "00000000-0000-4000-8000-000000000001", "type": "ssh", "name": "a", "host": "b",
         "own": {"port": "hunter2"}}]}"#;
    let error = connections_from_json(json).err().unwrap();
    assert!(matches!(
        error,
        FileError::Damaged(Place::Json { line: 3, .. })
    ));
    let texts = [error.to_string(), format!("{error:?}")];
    assert!(
        texts.iter().all(|text| !text.contains("hunter2")),
        "{texts:?}"
    );

    for json in [
        r#"{"version": 1, "secrets": "hunter2"}"#,
        r#"{"version": 1, "secrets": [{"id": "hunter2", "value": ""}]}"#,
        r#"{"version": 1, "secrets": [{"hunter2": 1}]}"#,
        r#"{"version": "hunter2"}"#,
    ] {
        let error = secrets_from_json(json.as_bytes()).err().unwrap();
        let texts = [error.to_string(), format!("{error:?}")];
        assert!(
            texts.iter().all(|text| !text.contains("hunter2")),
            "{texts:?}"
        );
    }
}

#[test]
fn unknown_field_is_an_error() {
    let server = json!({"id": uuid(1), "type": "ssh", "name": "a", "host": "b"});
    assert!(tree(json!([server])).is_ok());
    let mut more = server.clone();
    more["color"] = json!("red");
    assert!(tree(json!([more])).is_err());
    let mut more = server;
    more["own"] = json!({"colour": "red"});
    assert!(tree(json!([more])).is_err());

    let more = json!({"version": 1, "nodes": [], "more": 1}).to_string();
    assert!(connections_from_json(more.as_bytes()).is_err());
    let more = json!({"version": 1, "hosts": [], "more": 1}).to_string();
    assert!(known_hosts_from_json(more.as_bytes()).is_err());
    let more = json!({"version": 1, "secrets": [], "more": 1}).to_string();
    assert!(secrets_from_json(more.as_bytes()).is_err());
    let more = json!({"version": 1, "tabs": [], "active": null, "expanded": [], "more": 1});
    assert!(session_from_json(more.to_string().as_bytes()).is_err());
    let host = json!({"host": "a", "port": 22, "key": "k", "more": 1});
    let more = json!({"version": 1, "hosts": [host]}).to_string();
    assert!(known_hosts_from_json(more.as_bytes()).is_err());
}

#[test]
fn a_version_is_read_before_the_rest() {
    let newer = br#"{"version": 3, "servers": {"nobody": "knows"}}"#;
    let expected = Some(FileError::Newer { version: 3 });
    assert_eq!(connections_from_json(newer).err(), expected);
    assert_eq!(session_from_json(newer).err(), expected);
    assert_eq!(known_hosts_from_json(newer).err(), expected);
    assert_eq!(secrets_from_json(newer).err(), expected);

    let older = br#"{"version": 0, "nodes": []}"#;
    let expected = Some(FileError::Damaged(Place::Version));
    assert_eq!(connections_from_json(older).err(), expected);
    assert!(connections_from_json(br#"{"nodes": []}"#).is_err());
}

/// Byte for byte what the prototype has written.
#[test]
fn known_hosts_of_the_prototype_is_read() {
    let file = r#"{
  "version": 1,
  "hosts": [
    {
      "host": "2001:db8::1",
      "port": 2222,
      "key": "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+"
    },
    {
      "host": "web-01",
      "port": 22,
      "key": "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX"
    }
  ]
}"#;
    let records = known_hosts_from_json(file.as_bytes()).unwrap();
    let web = HostRecord {
        host: "web-01".to_owned(),
        port: 22,
        key: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX"
            .to_owned(),
    };
    assert_eq!(records.len(), 2);
    assert_eq!(records[1], web);
    let written = known_hosts_to_json(&records).unwrap();
    assert_eq!(str::from_utf8(&written).unwrap(), file);
}

#[test]
fn a_session_is_read_as_it_was_written() {
    let session = SessionState {
        tabs: vec![
            SavedTab::Server(node_id(1)),
            SavedTab::Address {
                host: "2001:db8::1".to_owned(),
                port: 2222,
                user: "admin".to_owned(),
            },
            SavedTab::Local("pwsh".to_owned()),
        ],
        active: Some(1),
        expanded: vec![node_id(2), node_id(3)],
    };
    for session in [session, SessionState::default()] {
        let json = session_to_json(&session).unwrap();
        assert_eq!(session_from_json(&json).unwrap(), session);
    }
}

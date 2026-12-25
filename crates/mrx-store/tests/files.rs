//! The JSON files: what is written is read back, and nothing strange is.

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
    let file = json!({"version": 1, "nodes": nodes});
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
fn a_tree_is_read_as_it_was_written() {
    let tree = tree(json!([
        {"id": uuid(1), "type": "folder", "name": "Prod",
         "own": {"user": "admin", "password": {"saved": uuid(100)}},
         "children": [
            {"id": uuid(2), "type": "ssh", "name": "web-01", "host": "192.0.2.10", "own": {"port": 2222}},
            {"id": uuid(3), "type": "folder", "name": "Пусто", "own": {}, "children": []}]},
        {"id": uuid(4), "type": "ssh", "name": "db", "host": "db.example", "own": all_settings(101)}
    ]))
    .unwrap();

    assert_eq!(tree.children(None), [node_id(1), node_id(4)]);
    assert_eq!(tree.children(Some(node_id(1))), [node_id(2), node_id(3)]);
    let folder = tree.get(node_id(1)).unwrap();
    assert_eq!(
        folder.own.password,
        Some(SecretSource::Saved(secret_id(100)))
    );
    assert_eq!(folder.own.port, None);
    let web = tree.get(node_id(2)).unwrap();
    assert!(matches!(&web.kind, NodeKind::Server { host, .. } if host == "192.0.2.10"));
    let own = &tree.get(node_id(4)).unwrap().own;
    assert_eq!(own.port, Some(2222));
    assert_eq!(own.user.as_deref(), Some("admin"));
    assert_eq!(own.auth, Some(AuthKind::KeyFile));
    assert_eq!(own.key_files.as_ref().map(Vec::len), Some(2));
    assert_eq!(own.password, Some(SecretSource::Ask));
    assert_eq!(own.passphrase, Some(SecretSource::Saved(secret_id(101))));
    assert_eq!(own.login_command.as_deref(), Some("tmux a \"x\""));
    assert_eq!(own.keepalive_secs, Some(0));

    let json = connections_to_json(&tree).unwrap();
    assert!(connections_from_json(&json).unwrap() == tree);
    // Nothing is written for what is inherited.
    let written: Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(
        written["nodes"][0]["children"][0]["own"],
        json!({"port": 2222})
    );
    assert!(
        connections_from_json(&connections_to_json(&Tree::default()).unwrap()).unwrap()
            == Tree::default()
    );
}

#[test]
fn a_tree_of_the_full_depth_is_read_back() {
    let deepest = tree(nested(MAX_DEPTH)).unwrap();
    assert!(deepest.get(node_id(MAX_DEPTH)).is_some());
    let json = connections_to_json(&deepest).unwrap();
    assert!(connections_from_json(&json).unwrap() == deepest);

    let error = tree(nested(MAX_DEPTH + 1)).err();
    assert_eq!(error, Some(FileError::Damaged(Place::Nodes)));
    // Far past the limit of serde_json.
    let error = tree(nested(500)).err();
    assert!(matches!(
        error,
        Some(FileError::Damaged(Place::Json { .. }))
    ));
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
    let newer = br#"{"version": 2, "servers": {"nobody": "knows"}}"#;
    let expected = Some(FileError::Newer { version: 2 });
    assert_eq!(connections_from_json(newer).err(), expected);
    assert_eq!(session_from_json(newer).err(), expected);
    assert_eq!(known_hosts_from_json(newer).err(), expected);
    assert_eq!(secrets_from_json(newer).err(), expected);

    let older = br#"{"version": 0, "nodes": []}"#;
    let expected = Some(FileError::Damaged(Place::Version));
    assert_eq!(connections_from_json(older).err(), expected);
    assert!(connections_from_json(br#"{"nodes": []}"#).is_err());
}

#[test]
fn nodes_that_are_not_a_tree_are_damaged() {
    let folder = json!({"id": uuid(1), "type": "folder", "name": "a"});
    let server = json!({"id": uuid(2), "type": "ssh", "name": "a", "host": "b"});
    assert!(tree(json!([folder, server])).is_ok());
    let with = |node: &Value, field: &str, value: Value| {
        let mut node = node.clone();
        node[field] = value;
        node
    };
    let saved = json!({"password": {"saved": uuid(9)}});
    for nodes in [
        json!([with(&folder, "host", json!("b"))]),
        json!([with(&server, "children", json!([]))]),
        json!([with(&server, "host", Value::Null)]),
        json!([with(&server, "name", json!(""))]),
        json!([server, server]),
        json!([
            with(&folder, "own", saved.clone()),
            with(&server, "own", saved)
        ]),
    ] {
        let error = tree(nodes.clone()).err();
        assert_eq!(error, Some(FileError::Damaged(Place::Nodes)), "{nodes}");
    }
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

#[test]
fn secrets_are_read_as_they_were_written() {
    let values = ["", "hunter2", "Щука \"\\\u{1}", "x\u{1F600}y"];
    let secrets: Secrets = (1..)
        .map(secret_id)
        .zip(values.map(SecretString::from))
        .collect();
    let json = secrets_to_json(&secrets).unwrap();
    // It never grew, so there is no copy of it in freed memory.
    assert_eq!(json.len(), json.capacity());
    let read = secrets_from_json(&json).unwrap();
    assert!(read == secrets);
    let second = read.get(secret_id(2)).unwrap();
    assert_eq!(second.expose_secret(), "hunter2");
}

#[test]
fn strange_secrets_are_damaged() {
    let secret = |number, value: &str| json!({"id": uuid(number), "value": value});
    let read = |secrets: Value| {
        let file = json!({"version": 1, "secrets": secrets}).to_string();
        secrets_from_json(file.as_bytes()).map(|secrets| secrets.iter().count())
    };
    assert_eq!(
        read(json!([secret(1, "aHVudGVyMg=="), secret(2, "")])),
        Ok(2)
    );
    for secrets in [
        json!([secret(1, "aHVudGVyMg=="), secret(1, "")]),
        json!([secret(1, "hunter2!")]),
        json!([secret(1, "aHVudGVyMg")]),
        // Not UTF-8.
        json!([secret(1, "/w==")]),
    ] {
        assert_eq!(read(secrets), Err(FileError::Damaged(Place::Secrets)));
    }
}

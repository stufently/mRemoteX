//! Which versions are read, and what version 2 of `connections.json` has.

use super::*;
use mrx_core::{Document, Origin, OriginSource};
use mrx_store::{Sums, vault_from_json, vault_to_json};

/// Byte for byte what a program of version 1 has written.
const VERSION_1: &str = r#"{
  "version": 1,
  "nodes": [
    {
      "id": "00000000-0000-4000-8000-000000000001",
      "type": "folder",
      "name": "Prod",
      "own": {
        "user": "admin"
      },
      "children": [
        {
          "id": "00000000-0000-4000-8000-000000000002",
          "type": "ssh",
          "name": "web-01",
          "host": "192.0.2.10",
          "own": {}
        }
      ]
    }
  ]
}"#;

fn imported() -> Value {
    json!([
        {"id": uuid(1), "type": "folder", "name": "Prod", "description": "Боевые",
         "origin": {"from": "mremoteng", "key": "8c0e"}, "own": {}, "children": [
            {"id": uuid(2), "type": "foreign", "protocol": "RDP", "name": "win-01",
             "host": "192.0.2.30", "description": "Test",
             "origin": {"from": "mremoteng", "key": "8c0f"}, "own": {"port": 3389}},
            {"id": uuid(3), "type": "foreign", "protocol": "VNC", "name": "no address",
             "host": "", "own": {}}]},
        {"id": uuid(4), "type": "ssh", "name": "web", "host": "192.0.2.10",
         "origin": {"from": "ssh_config", "key": "web"}, "own": {}}
    ])
}

#[test]
fn version_1_is_read() {
    let tree = connections_from_json(VERSION_1.as_bytes()).unwrap();
    let web = tree.get(node_id(2)).unwrap();
    assert!(web.description.is_empty() && web.origin.is_none());
    // Only the number is another one for a tree with nothing new.
    let written = connections_to_json(&tree).unwrap();
    let expected = VERSION_1.replace("\"version\": 1", "\"version\": 2");
    assert_eq!(str::from_utf8(&written).unwrap(), expected);

    let tree = connections_from_json(&written).unwrap();
    let document = Document {
        tree,
        ..Document::default()
    };
    let json = vault_to_json(&document, &Sums::new()).unwrap();
    let mut old: Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(old["connections"]["version"], 2);
    old["connections"]["version"] = json!(1);
    let (read, _) = vault_from_json(old.to_string().as_bytes()).unwrap();
    assert!(read == document);
}

#[test]
fn new_fields_are_read_as_they_were_written() {
    let read = tree(imported()).unwrap();
    let origin = |source, key: &str| {
        let key = key.to_owned();
        Some(Origin { source, key })
    };
    let win = read.get(node_id(2)).unwrap();
    assert_eq!(win.description, "Test");
    assert!(win.origin == origin(OriginSource::MremoteNg, "8c0f"));
    assert!(matches!(&win.kind, NodeKind::Foreign { protocol, host }
        if protocol == "RDP" && host == "192.0.2.30"));
    assert_eq!(win.own.port, Some(3389));
    let web = read.get(node_id(4)).unwrap();
    assert!(web.origin == origin(OriginSource::SshConfig, "web"));

    // Every field, and none that is empty.
    let json = connections_to_json(&read).unwrap();
    let written: Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(written, json!({"version": 2, "nodes": imported()}));
    assert!(connections_from_json(&json).unwrap() == read);
}

#[test]
fn each_file_has_its_own_version() {
    let newer = |version| Some(FileError::Newer { version });
    let file = |version: u32| json!({"version": version, "future": []}).to_string();
    let two = file(2);
    assert_eq!(known_hosts_from_json(two.as_bytes()).err(), newer(2));
    assert_eq!(secrets_from_json(two.as_bytes()).err(), newer(2));
    assert_eq!(vault_from_json(two.as_bytes()).err(), newer(2));
    assert_eq!(connections_from_json(file(3).as_bytes()).err(), newer(3));
    assert_eq!(session_from_json(file(4).as_bytes()).err(), newer(4));
    assert!(tree(json!([])).is_ok());

    let json = vault_to_json(&Document::default(), &Sums::new()).unwrap();
    let good: Value = serde_json::from_slice(&json).unwrap();
    for (part, version) in [
        ("connections", 3),
        ("session", 4),
        ("known_hosts", 2),
        ("secrets", 2),
    ] {
        assert_eq!(good[part]["version"], version - 1, "{part}");
        let mut other = good.clone();
        other[part]["version"] = json!(version);
        let read = vault_from_json(other.to_string().as_bytes());
        assert_eq!(read.err(), newer(version), "{part}");
        // A newer part counts before a damaged one.
        let damaged = if part == "session" {
            "secrets"
        } else {
            "session"
        };
        other[damaged]["version"] = json!(0);
        let read = vault_from_json(other.to_string().as_bytes());
        assert_eq!(read.err(), newer(version), "{part}");
    }
}

#[test]
fn a_foreign_node_has_only_its_own_fields() {
    let foreign =
        json!({"id": uuid(1), "type": "foreign", "protocol": "RDP", "name": "a", "host": "b"});
    let server = json!({"id": uuid(2), "type": "ssh", "name": "a", "host": "b"});
    assert!(tree(json!([foreign, server])).is_ok());
    let with = |node: &Value, field: &str, value: Value| {
        let mut node = node.clone();
        node[field] = value;
        node
    };
    let origin = json!({"from": "mremoteng", "key": "1"});
    for nodes in [
        json!([with(&foreign, "children", json!([]))]),
        json!([with(&foreign, "protocol", Value::Null)]),
        json!([with(&foreign, "protocol", json!(""))]),
        json!([with(&foreign, "host", Value::Null)]),
        json!([with(&foreign, "description", json!("a\nb"))]),
        json!([with(&server, "protocol", json!("SSH"))]),
        json!([
            with(&foreign, "origin", origin.clone()),
            with(&server, "origin", origin)
        ]),
    ] {
        let error = tree(nodes.clone()).err();
        assert_eq!(error, Some(FileError::Damaged(Place::Nodes)), "{nodes}");
    }
    let unknown = json!({"from": "putty", "key": "1"});
    assert!(tree(json!([with(&server, "origin", unknown)])).is_err());
}

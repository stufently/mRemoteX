use super::*;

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

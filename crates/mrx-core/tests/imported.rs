//! What an import leaves in the tree: descriptions, origins and foreign connections.

mod common;

use common::{
    folder, names, password_id, refused, run, save_password, secret, server, set_host, text,
    with_props,
};
use mrx_core::{
    BadNode, Command, CommandError, Document, LoginChange, Node, NodeId, NodeKind, Origin,
    OriginSource, SecretKind, Tree, clean_line,
};

/// The nodes of the branches, folders before what is in them.
fn nodes(tree: &Tree, parent: Option<NodeId>) -> Vec<Node> {
    let mut list = Vec::new();
    for &id in tree.children(parent) {
        list.push(tree.get(id).unwrap().clone());
        list.extend(nodes(tree, Some(id)));
    }
    list
}

/// The same document with a node that no command makes.
fn with_node(doc: &Document, id: NodeId, change: impl FnOnce(&mut Node)) -> Document {
    let mut list = nodes(&doc.tree, None);
    change(list.iter_mut().find(|node| node.id == id).unwrap());
    Document {
        tree: Tree::from_nodes(list).unwrap(),
        ..doc.clone()
    }
}

fn origin(key: &str) -> Option<Origin> {
    Some(Origin {
        source: OriginSource::MremoteNg,
        key: key.to_owned(),
    })
}

fn foreign(host: &str) -> NodeKind {
    NodeKind::Foreign {
        protocol: "RDP".to_owned(),
        host: host.to_owned(),
    }
}

fn describe(id: NodeId, text: &str) -> Command {
    let text = text.to_owned();
    Command::SetDescription { id, text }
}

fn description(doc: &Document, id: NodeId) -> &str {
    &doc.tree.get(id).unwrap().description
}

#[test]
fn copy_forgets_where_it_came_from() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let web = server(&mut doc, Some(prod), "web");
    run(&mut doc, describe(web, "The first one"));
    let doc = with_node(&doc, prod, |node| node.origin = origin("1"));
    let mut doc = with_node(&doc, web, |node| node.origin = origin("2"));

    let copy = run(&mut doc, Command::Duplicate { id: prod }).unwrap();
    let inside = doc.tree.children(Some(copy))[0];
    for id in [copy, inside] {
        assert!(doc.tree.get(id).unwrap().origin.is_none());
    }
    assert_eq!(description(&doc, inside), "The first one");
    assert!(doc.tree.get(prod).unwrap().origin == origin("1"));
    assert!(doc.tree.get(web).unwrap().origin == origin("2"));
    assert!(Tree::from_nodes(nodes(&doc.tree, None)).is_ok());
}

#[test]
fn foreign_node_has_no_login() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let web = server(&mut doc, Some(prod), "web");
    let win = server(&mut doc, Some(prod), "win");
    save_password(&mut doc, prod, "one");
    save_password(&mut doc, win, "two");
    let mut doc = with_node(&doc, win, |node| node.kind = foreign("192.0.2.30"));

    // Both get another user, but only one of them logs in.
    let user = with_props(&doc, prod, |own| own.user = Some("root".to_owned()));
    let error = refused(&mut doc, user);
    assert_eq!(error, CommandError::LoginChanges(vec![web]));
    let user = with_props(&doc, win, |own| own.user = Some("admin".to_owned()));
    run(&mut doc, user);
    let change = Command::Move {
        id: win,
        parent: None,
        index: 0,
    };
    run(&mut doc, change);
    assert_eq!(names(&doc.tree, None), ["win", "Prod"]);

    assert_eq!(
        refused(&mut doc, set_host(win, "192.0.2.31")),
        CommandError::NoSuchNode
    );
    let name = "x".to_owned();
    let parent = Some(win);
    for command in [
        Command::AddFolder {
            parent,
            name: name.clone(),
        },
        Command::AddServer {
            parent,
            host: name.clone(),
            name,
        },
        common::move_to(web, parent),
    ] {
        assert_eq!(refused(&mut doc, command), CommandError::ParentIsServer);
    }

    // The password can still be looked up, copied with the node and removed.
    let old = doc.tree.resolve(win).unwrap().password.value;
    assert!(old == mrx_core::Secret::Saved(password_id(&doc, win)));
    let copy = run(&mut doc, Command::Duplicate { id: win }).unwrap();
    assert!(doc.tree.get(copy).unwrap().kind == foreign("192.0.2.30"));
    assert_eq!(text(&doc, password_id(&doc, copy)), Some("two"));
    let removed = secret(win, SecretKind::Password, None);
    assert!(doc.apply(removed, LoginChange::Refuse).is_ok());
}

#[test]
fn search_finds_the_description() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    let win = server(&mut doc, None, "win");
    server(&mut doc, None, "db");
    run(&mut doc, describe(web, "Резервный узел"));
    let doc = with_node(&doc, win, |node| node.kind = foreign("192.0.2.30"));
    assert_eq!(doc.tree.find("РЕЗЕРВ"), [web]);
    assert_eq!(doc.tree.find("2.30"), [win]);
}

#[test]
fn description_is_one_line() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let web = server(&mut doc, Some(prod), "web");
    for id in [prod, web] {
        run(&mut doc, describe(id, "a\r\nb"));
        assert_eq!(description(&doc, id), "a b");
    }
    let longest = "x".repeat(4096);
    run(&mut doc, describe(web, &longest));
    assert_eq!(description(&doc, web), longest);
    let error = refused(&mut doc, describe(web, &(longest.clone() + "x")));
    assert_eq!(error, CommandError::BadDescription);
    // The limit is for what is kept.
    run(&mut doc, describe(web, &(longest.clone() + "\r\n")));
    run(&mut doc, describe(web, ""));
    assert_eq!(description(&doc, web), "");
    run(&mut doc, Command::Remove { id: web });
    let gone = describe(web, "a");
    assert_eq!(refused(&mut doc, gone), CommandError::NoSuchNode);

    for bad in ["a\nb", &(longest + "x")] {
        let mut list = nodes(&doc.tree, None);
        list[0].description = bad.to_owned();
        assert!(Tree::from_nodes(list) == Err(BadNode(prod)));
    }
}

#[test]
fn a_run_of_control_characters_is_one_space() {
    for (text, line) in [
        ("", ""),
        ("a b", "a b"),
        ("a  b", "a  b"),
        ("a\r\n\t\0b\nc", "a b c"),
        ("a\u{2028}b", "a b"),
        ("\r\n a \n", "a"),
        ("\n", ""),
    ] {
        assert_eq!(clean_line(text), line, "{text:?}");
    }
}

#[test]
fn a_foreign_connection_can_have_any_line_as_its_host() {
    let mut doc = Document::default();
    let win = server(&mut doc, None, "win");
    let check = |protocol: &str, host: &str| {
        let mut list = nodes(&doc.tree, None);
        let (protocol, host) = (protocol.to_owned(), host.to_owned());
        list[0].kind = NodeKind::Foreign { protocol, host };
        match Tree::from_nodes(list) {
            Ok(_) => true,
            Err(bad) => {
                assert_eq!(bad, BadNode(win));
                false
            }
        }
    };
    let long = "x".repeat(4097);
    assert!(check("RDP", "") && check("HTTPS", "https://192.0.2.30/a b"));
    assert!(check("RDP", &long[1..]) && check(&long[1..], "a"));
    for (protocol, host) in [
        ("", "a"),
        ("RDP\n", "a"),
        ("RDP", "a\nb"),
        ("RDP", long.as_str()),
        (&long, "a"),
    ] {
        assert!(!check(protocol, host), "{protocol:?} {host:?}");
    }
}

#[test]
fn two_nodes_cannot_have_one_origin() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    server(&mut doc, Some(prod), "web");
    let list = |first: Option<Origin>, second: Option<Origin>| {
        let mut list = nodes(&doc.tree, None);
        let bad = BadNode(list[1].id);
        list[0].origin = first;
        list[1].origin = second;
        (Tree::from_nodes(list), bad)
    };
    let (tree, bad) = list(origin("1"), origin("1"));
    assert!(tree == Err(bad));
    let other = Origin {
        source: OriginSource::SshConfig,
        key: "1".to_owned(),
    };
    for second in [origin("2"), Some(other), None] {
        assert!(list(origin("1"), second).0.is_ok());
    }
    assert!(list(None, None).0.is_ok());
}

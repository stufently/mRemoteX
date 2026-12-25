mod common;

use common::{allow, folder, names, refused, run, save_password, server, set_host};
use mrx_core::{
    BadNode, Command, CommandError, Document, MAX_DEPTH, Node, NodeId, NodeKind, Props,
    SecretSource, Tree,
};

/// All nodes, folders before what is in them.
fn nodes(tree: &Tree) -> Vec<Node> {
    fn add(tree: &Tree, parent: Option<NodeId>, list: &mut Vec<Node>) {
        for &id in tree.children(parent) {
            list.push(tree.get(id).unwrap().clone());
            add(tree, Some(id), list);
        }
    }
    let mut list = Vec::new();
    add(tree, None, &mut list);
    list
}

fn sample() -> Document {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    server(&mut doc, Some(prod), "web");
    let eu = folder(&mut doc, Some(prod), "EU");
    let db = server(&mut doc, Some(eu), "db");
    save_password(&mut doc, db, "one");
    server(&mut doc, None, "home");
    doc
}

#[test]
fn find_ignores_case_in_cyrillic() {
    let mut doc = Document::default();
    let last = server(&mut doc, None, "last");
    let prod = folder(&mut doc, None, "Боевые");
    let web = server(&mut doc, Some(prod), "Щука-боевая");
    let other = server(&mut doc, Some(prod), "other");
    allow(&mut doc, set_host(other, "ЩУКА.example"));
    let index = usize::MAX;
    let parent = None;
    run(
        &mut doc,
        Command::Move {
            id: last,
            parent,
            index,
        },
    );

    assert_eq!(doc.tree.find("щУКА"), [web, other]);
    assert_eq!(doc.tree.find("БОЕВ"), [prod, web]);
    assert_eq!(doc.tree.find(" .EXAMPLE "), [web, other, last]);
    assert!(doc.tree.find("nothing").is_empty());
    assert!(doc.tree.find("  ").is_empty());
}

#[test]
fn a_move_counts_the_index_without_the_moved_node() {
    let mut doc = Document::default();
    let a = server(&mut doc, None, "a");
    for name in ["b", "c", "d"] {
        server(&mut doc, None, name);
    }
    let mut to = |index, expected: [&str; 4]| {
        let parent = None;
        let id = a;
        run(&mut doc, Command::Move { id, parent, index });
        assert_eq!(names(&doc.tree, None), expected);
    };
    to(1, ["b", "a", "c", "d"]);
    to(3, ["b", "c", "d", "a"]);
    to(0, ["a", "b", "c", "d"]);
    to(99, ["b", "c", "d", "a"]);
}

#[test]
fn a_tree_is_at_most_32_levels_deep() {
    assert_eq!(MAX_DEPTH, 32);
    let mut doc = Document::default();
    let mut chain = vec![folder(&mut doc, None, "f")];
    while chain.len() < MAX_DEPTH {
        let parent = chain.last().copied();
        chain.push(folder(&mut doc, parent, "f"));
    }
    let parent = chain.last().copied();
    let name = String::from("x");
    let host = name.clone();
    let command = Command::AddServer { parent, name, host };
    assert_eq!(refused(&mut doc, command), CommandError::TooDeep);

    // A branch counts with everything in it.
    let top = folder(&mut doc, None, "top");
    server(&mut doc, Some(top), "web");
    let into = |parent| common::move_to(top, Some(parent));
    assert_eq!(
        refused(&mut doc, into(chain[MAX_DEPTH - 2])),
        CommandError::TooDeep
    );
    run(&mut doc, into(chain[MAX_DEPTH - 3]));
}

#[test]
fn a_tree_is_rebuilt_from_its_nodes() {
    let doc = sample();
    assert!(Tree::from_nodes(nodes(&doc.tree)).unwrap() == doc.tree);
}

#[test]
fn a_tree_is_not_rebuilt_from_bad_nodes() {
    let doc = sample();
    // The order is Prod, web, EU, db, home.
    let check = |position: usize, change: &dyn Fn(&mut Vec<Node>)| {
        let mut list = nodes(&doc.tree);
        change(&mut list);
        let bad = BadNode(list[position].id);
        assert!(Tree::from_nodes(list) == Err(bad), "node {position}");
    };
    check(4, &|list| list[4].id = list[0].id);
    check(1, &|list| list.swap(0, 4)); // web comes before its folder
    check(4, &|list| list[4].parent = Some(list[1].id));
    check(0, &|list| list[0].parent = Some(list[0].id));
    check(0, &|list| list[0].name = String::from(" "));
    check(0, &|list| list[0].name = String::from("a\nb"));
    check(1, &|list| set_host_of(&mut list[1], "a b"));
    check(1, &|list| set_host_of(&mut list[1], "fe80::1%eth0/x"));
    check(1, &|list| list[1].own.port = Some(0));
    check(4, &|list| list[4].own.passphrase = list[3].own.password);
    check(3, &|list| list[3].own.passphrase = list[3].own.password);
}

fn set_host_of(node: &mut Node, new: &str) {
    if let NodeKind::Server { host, .. } = &mut node.kind {
        *host = new.to_owned();
    }
}

#[test]
fn a_rebuilt_tree_is_not_too_deep() {
    let doc = sample();
    let mut list = vec![nodes(&doc.tree).remove(0)];
    // New ids come from other documents.
    for _ in 0..MAX_DEPTH {
        let mut other = Document::default();
        let id = folder(&mut other, None, "f");
        let mut node = other.tree.get(id).unwrap().clone();
        node.parent = list.last().map(|last: &Node| last.id);
        list.push(node);
    }
    let last = BadNode(list[MAX_DEPTH].id);
    assert!(Tree::from_nodes(list.clone()) == Err(last));
    list.pop();
    assert!(Tree::from_nodes(list).is_ok());
}

#[test]
fn unknown_nodes_have_nothing() {
    let mut doc = sample();
    let gone = server(&mut doc, None, "gone");
    run(&mut doc, Command::Remove { id: gone });
    assert!(doc.tree.get(gone).is_none());
    assert!(doc.tree.children(Some(gone)).is_empty());
    assert!(doc.tree.resolve(gone).is_none());
    assert!(Props::default().password != Some(SecretSource::Ask));
}

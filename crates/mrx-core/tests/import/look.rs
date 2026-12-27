//! What is in the tree after an import.

use mrx_core::{Document, Node, NodeId, Props, Resolved, Secret, Tree};

use crate::common::text;
use crate::file::origin;

/// Folders before what is in them.
pub fn nodes(tree: &Tree, parent: Option<NodeId>) -> Vec<Node> {
    let mut list = Vec::new();
    for &id in tree.children(parent) {
        list.push(tree.get(id).unwrap().clone());
        list.extend(nodes(tree, Some(id)));
    }
    list
}

pub fn find(doc: &Document, key: &str) -> Option<NodeId> {
    let nodes = nodes(&doc.tree, None);
    let node = nodes.iter().find(|node| node.origin == Some(origin(key)));
    node.map(|node| node.id)
}

pub fn id(doc: &Document, key: &str) -> NodeId {
    find(doc, key).unwrap()
}

pub fn own<'a>(doc: &'a Document, key: &str) -> &'a Props {
    &doc.tree.get(id(doc, key)).unwrap().own
}

pub fn resolved(doc: &Document, key: &str) -> Resolved {
    doc.tree.resolve(id(doc, key)).unwrap()
}

/// None: it asks.
pub fn password<'a>(doc: &'a Document, key: &str) -> Option<&'a str> {
    match resolved(doc, key).password.value {
        Secret::Saved(id) => text(doc, id),
        Secret::Ask => None,
    }
}

/// Port, user and saved password.
pub fn login<'a>(doc: &'a Document, key: &str) -> (u16, Option<String>, Option<&'a str>) {
    let settings = resolved(doc, key);
    (settings.port.value, settings.user.value, password(doc, key))
}

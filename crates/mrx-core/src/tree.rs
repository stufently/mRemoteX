//! Folders and servers. The tree changes only through `Document::apply`.

mod load;

use std::collections::BTreeMap;
use std::{fmt, iter};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::origin::Origin;
use crate::props::Props;
pub use load::BadNode;

/// How many nodes can be on the way from the top to a node, with the node itself.
/// Nested JSON takes two levels for each, and serde_json reads at most 127.
pub const MAX_DEPTH: usize = 32;

/// Of a description, of each text of a foreign connection, and of a folder or command of a session.
pub(crate) const MAX_TEXT_BYTES: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct NodeId(Uuid);

impl NodeId {
    pub(crate) fn random() -> Self {
        Self(Uuid::new_v4())
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Protocol {
    Ssh,
}

#[derive(Clone, PartialEq, Eq)]
pub enum NodeKind {
    Folder,
    Server {
        protocol: Protocol,
        host: String,
    },
    /// A connection of another program that this one cannot open. It is only kept.
    Foreign {
        /// As that program names it.
        protocol: String,
        /// Can be empty, and need not be a host for SSH.
        host: String,
    },
}

#[derive(Clone, PartialEq)]
pub struct Node {
    pub id: NodeId,
    /// None: at the top.
    pub parent: Option<NodeId>,
    pub name: String,
    pub kind: NodeKind,
    /// One line. Empty: there is none.
    pub description: String,
    /// Some: it was imported.
    pub origin: Option<Origin>,
    /// Only what is set here and not inherited.
    pub own: Props,
}

#[derive(Clone, PartialEq)]
struct Entry {
    node: Node,
    children: Vec<NodeId>,
}

#[derive(Clone, PartialEq, Default)]
pub struct Tree {
    entries: BTreeMap<NodeId, Entry>,
    top: Vec<NodeId>,
}

impl Tree {
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.entries.get(&id).map(|entry| &entry.node)
    }

    /// In the order of the window. None: the top. Empty for a server or an unknown node.
    pub fn children(&self, parent: Option<NodeId>) -> &[NodeId] {
        match parent {
            None => &self.top,
            Some(id) => self.entries.get(&id).map_or(&[], |entry| &entry.children),
        }
    }

    /// Nodes with the text in the name, the host or the description, in the order of the
    /// window. Upper and lower case are the same. A blank text finds nothing.
    pub fn find(&self, query: &str) -> Vec<NodeId> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let matches = |text: &str| text.to_lowercase().contains(&query);
        let mut found = Vec::new();
        for &top in &self.top {
            found.extend(self.branch(top).into_iter().filter(|&id| {
                self.get(id).is_some_and(|node| {
                    let host = match &node.kind {
                        NodeKind::Folder => "",
                        NodeKind::Server { host, .. } | NodeKind::Foreign { host, .. } => host,
                    };
                    [&node.name, host, &node.description]
                        .into_iter()
                        .any(matches)
                })
            }));
        }
        found
    }

    /// The node and all above it, nearest first.
    pub(crate) fn path(&self, id: NodeId) -> impl Iterator<Item = &Node> {
        iter::successors(self.get(id), |node| {
            node.parent.and_then(|parent| self.get(parent))
        })
    }

    pub(crate) fn depth(&self, id: NodeId) -> usize {
        self.path(id).count()
    }

    /// The node and all below it, in the order of the window.
    pub(crate) fn branch(&self, id: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut open = vec![id];
        while let Some(id) = open.pop() {
            found.push(id);
            open.extend(self.children(Some(id)).iter().rev());
        }
        found
    }

    /// In no order that means something.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.entries.values().map(|entry| &entry.node)
    }

    pub(crate) fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.entries.get_mut(&id).map(|entry| &mut entry.node)
    }

    /// The caller has checked the parent. An index past the end means the end.
    pub(crate) fn insert(&mut self, node: Node, index: usize) {
        let (id, parent) = (node.id, node.parent);
        let children = Vec::new();
        self.entries.insert(id, Entry { node, children });
        self.link(id, parent, index);
    }

    /// The caller has checked that the parent is not in the branch of the node.
    pub(crate) fn relocate(&mut self, id: NodeId, parent: Option<NodeId>, index: usize) {
        self.unlink(id);
        if let Some(node) = self.get_mut(id) {
            node.parent = parent;
        }
        self.link(id, parent, index);
    }

    pub(crate) fn remove(&mut self, id: NodeId) {
        self.unlink(id);
        for id in self.branch(id) {
            self.entries.remove(&id);
        }
    }

    fn link(&mut self, id: NodeId, parent: Option<NodeId>, index: usize) {
        if let Some(siblings) = self.siblings_mut(parent) {
            siblings.insert(index.min(siblings.len()), id);
        }
    }

    fn unlink(&mut self, id: NodeId) {
        let parent = self.get(id).and_then(|node| node.parent);
        if let Some(siblings) = self.siblings_mut(parent) {
            siblings.retain(|&other| other != id);
        }
    }

    fn siblings_mut(&mut self, parent: Option<NodeId>) -> Option<&mut Vec<NodeId>> {
        match parent {
            None => Some(&mut self.top),
            Some(id) => self.entries.get_mut(&id).map(|entry| &mut entry.children),
        }
    }
}

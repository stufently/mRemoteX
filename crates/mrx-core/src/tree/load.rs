//! Building a tree from what was saved.

use std::collections::BTreeSet;

use super::{MAX_DEPTH, Node, NodeId, NodeKind, Tree};
use crate::address::{clean_host, clean_name};

/// The first node that cannot be in a tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
#[error("a folder or server in the list is not valid")]
pub struct BadNode(pub NodeId);

impl Tree {
    /// Builds a tree that was saved. A folder comes before what is in it, and nodes of
    /// one folder come in their order. Checks all that the commands guarantee.
    pub fn from_nodes(nodes: impl IntoIterator<Item = Node>) -> Result<Self, BadNode> {
        let mut tree = Self::default();
        let mut secrets = BTreeSet::new();
        for node in nodes {
            let bad = BadNode(node.id);
            let parent_is_valid = node.parent.is_none_or(|parent| {
                let folder = tree.get(parent).map(|parent| &parent.kind);
                folder == Some(&NodeKind::Folder) && tree.depth(parent) < MAX_DEPTH
            });
            let new = !tree.entries.contains_key(&node.id)
                && node.own.secrets().all(|secret| secrets.insert(secret));
            if !(new && parent_is_valid && node.is_valid()) {
                return Err(bad);
            }
            tree.insert(node, usize::MAX);
        }
        Ok(tree)
    }
}

impl Node {
    fn is_valid(&self) -> bool {
        let host_is_valid = match &self.kind {
            NodeKind::Folder => true,
            NodeKind::Server { host, .. } => clean_host(host).as_ref() == Some(host),
        };
        host_is_valid
            && clean_name(&self.name).as_ref() == Some(&self.name)
            && self.own.port != Some(0)
    }
}

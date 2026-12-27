use std::collections::BTreeMap;

use super::Edit;
use crate::command::CommandError;
use crate::props::{SecretId, SecretSource};
use crate::tree::{Node, NodeId};

impl Edit<'_> {
    pub(in crate::command) fn duplicate(&mut self, id: NodeId) -> Result<NodeId, CommandError> {
        let parent = self.node(id)?.parent;
        let siblings = self.tree.children(parent);
        let place = siblings.iter().position(|&other| other == id);
        let place = place.map_or(usize::MAX, |place| place + 1);

        let old: Vec<Node> = self
            .tree
            .branch(id)
            .into_iter()
            .filter_map(|id| self.tree.get(id).cloned())
            .collect();
        let new_ids: BTreeMap<_, _> = old.iter().map(|node| (node.id, NodeId::random())).collect();
        for mut node in old {
            let is_root = node.id == id;
            node.id = new_ids[&node.id];
            // The next import must find only the original.
            node.origin = None;
            node.own.password = self.copy_secret(node.own.password);
            node.own.passphrase = self.copy_secret(node.own.passphrase);
            if is_root {
                node.name.push_str(" (copy)");
                self.tree.insert(node, place);
            } else {
                node.parent = node.parent.map(|parent| new_ids[&parent]);
                self.tree.insert(node, usize::MAX);
            }
        }
        Ok(new_ids[&id])
    }

    /// The same value under its own id.
    fn copy_secret(&mut self, source: Option<SecretSource>) -> Option<SecretSource> {
        let Some(SecretSource::Saved(old)) = source else {
            return source;
        };
        // A lost value is asked for, and so is its copy.
        let Some(value) = self.secrets.get(old) else {
            return Some(SecretSource::Ask);
        };
        let new = SecretId::random();
        self.added.push((new, value.clone()));
        Some(SecretSource::Saved(new))
    }
}

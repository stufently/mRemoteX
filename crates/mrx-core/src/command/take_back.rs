//! The way back from a command, for a change that must be saved or not be there at all.

use crate::document::{Document, Secrets};
use crate::tree::{NodeId, Tree};

/// The connections before a command. No `Debug`: it has the passwords.
pub struct Before {
    pub(super) tree: Tree,
    secrets: Secrets,
}

impl Before {
    pub fn of(document: &Document) -> Self {
        Self {
            tree: document.tree.clone(),
            secrets: document.secrets.clone(),
        }
    }
}

impl Document {
    /// `after` is the tree right after the command. Passwords and passphrases that were saved
    /// or removed since then stay so. `false`: anything else has changed since, and nothing
    /// happens.
    pub fn take_back(&mut self, before: Before, after: &Tree) -> bool {
        if without_secrets(&self.tree) != without_secrets(after) {
            return false;
        }
        let mut tree = before.tree;
        for node in self.tree.nodes() {
            let (Some(old), Some(back)) = (after.get(node.id), tree.get_mut(node.id)) else {
                continue;
            };
            // Each new value has a new id.
            if node.own.password != old.own.password {
                back.own.password = node.own.password;
            }
            if node.own.passphrase != old.own.passphrase {
                back.own.passphrase = node.own.passphrase;
            }
        }
        self.tree = tree;
        let secrets = before.secrets.into_iter().collect();
        self.secrets.update(secrets, &self.tree);
        true
    }
}

/// To compare everything else.
fn without_secrets(tree: &Tree) -> Tree {
    let mut tree = tree.clone();
    let ids: Vec<NodeId> = tree.nodes().map(|node| node.id).collect();
    for id in ids {
        if let Some(node) = tree.get_mut(id) {
            (node.own.password, node.own.passphrase) = (None, None);
        }
    }
    tree
}

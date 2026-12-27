//! Everything that is saved, apart from the settings of the window.

use std::collections::{BTreeMap, BTreeSet};

use secrecy::{ExposeSecret, SecretString};

use crate::props::SecretId;
use crate::tree::{NodeId, Tree};

#[derive(Clone, PartialEq, Default)]
pub struct Document {
    pub tree: Tree,
    pub secrets: Secrets,
    pub known_hosts: Vec<HostRecord>,
    pub session: SessionState,
}

/// Saved passwords and passphrases. No `Debug` and no `Serialize`, on purpose.
#[derive(Clone, Default)]
pub struct Secrets(BTreeMap<SecretId, SecretString>);

impl Secrets {
    pub fn get(&self, id: SecretId) -> Option<&SecretString> {
        self.0.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (SecretId, &SecretString)> {
        self.0.iter().map(|(&id, value)| (id, value))
    }

    pub(crate) fn into_iter(self) -> impl Iterator<Item = (SecretId, SecretString)> {
        self.0.into_iter()
    }

    /// Adds the new values and forgets those that no node uses.
    pub(crate) fn update(&mut self, added: Vec<(SecretId, SecretString)>, tree: &Tree) {
        self.0.extend(added);
        let used: BTreeSet<_> = tree.nodes().flat_map(|node| node.own.secrets()).collect();
        self.0.retain(|id, _| used.contains(id));
    }
}

impl FromIterator<(SecretId, SecretString)> for Secrets {
    fn from_iter<I: IntoIterator<Item = (SecretId, SecretString)>>(values: I) -> Self {
        Self(values.into_iter().collect())
    }
}

impl PartialEq for Secrets {
    fn eq(&self, other: &Self) -> bool {
        let same = |(a, b): ((SecretId, &SecretString), (SecretId, &SecretString))| {
            a.0 == b.0 && a.1.expose_secret() == b.1.expose_secret()
        };
        self.0.len() == other.0.len() && self.iter().zip(other.iter()).all(same)
    }
}

/// The key that a server had when the user agreed to it.
#[derive(Clone, PartialEq, Eq)]
pub struct HostRecord {
    pub host: String,
    pub port: u16,
    pub key: String,
}

/// What the window opens again at the next start.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SessionState {
    pub tabs: Vec<SavedTab>,
    pub active: Option<usize>,
    /// Folders that are open in the tree.
    pub expanded: Vec<NodeId>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum SavedTab {
    Server(NodeId),
    /// A quick connection that is not in the tree.
    Address {
        host: String,
        port: u16,
        user: String,
    },
    /// The id of a local shell.
    Local(String),
}

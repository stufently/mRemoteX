//! Settings of a node and what it inherits from its folders.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::tree::{Node, NodeId, Tree};

pub(crate) const DEFAULT_PORT: u16 = 22;
pub const DEFAULT_KEEPALIVE_SECS: u32 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthKind {
    Password,
    KeyFile,
}

/// Names one saved value. A new value gets a new id, even for the same node.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct SecretId(Uuid);

impl SecretId {
    pub(crate) fn random() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecretSource {
    Ask,
    Saved(SecretId),
}

/// Own settings of a node. None: the value comes from the folder.
#[derive(Clone, PartialEq, Default)]
pub struct Props {
    pub port: Option<u16>,
    /// An empty text: no user, whatever the folder says.
    pub user: Option<String>,
    pub auth: Option<AuthKind>,
    pub key_files: Option<Vec<PathBuf>>,
    pub password: Option<SecretSource>,
    /// Counts only next to `key_files` of the same node.
    pub passphrase: Option<SecretSource>,
    /// An empty text: no command, whatever the folder says.
    pub login_command: Option<String>,
    /// 0 turns it off.
    pub keepalive_secs: Option<u32>,
}

impl Props {
    pub(crate) fn secrets(&self) -> impl Iterator<Item = SecretId> {
        let sources = [self.password, self.passphrase];
        sources.into_iter().filter_map(|source| match source {
            Some(SecretSource::Saved(id)) => Some(id),
            Some(SecretSource::Ask) | None => None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Own,
    Folder(NodeId),
    Default,
}

#[derive(Clone, PartialEq)]
pub struct Sourced<T> {
    pub value: T,
    pub from: Source,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Secret {
    Ask,
    Saved(SecretId),
}

impl From<SecretSource> for Secret {
    fn from(source: SecretSource) -> Self {
        match source {
            SecretSource::Ask => Self::Ask,
            SecretSource::Saved(id) => Self::Saved(id),
        }
    }
}

/// The settings that count for a node, each with the place it comes from.
#[derive(Clone, PartialEq)]
pub struct Resolved {
    pub port: Sourced<u16>,
    pub user: Sourced<Option<String>>,
    pub auth: Sourced<AuthKind>,
    pub key_files: Sourced<Vec<PathBuf>>,
    pub password: Sourced<Secret>,
    pub passphrase: Sourced<Secret>,
    pub login_command: Sourced<Option<String>>,
    pub keepalive_secs: Sourced<u32>,
}

impl Tree {
    pub fn resolve(&self, id: NodeId) -> Option<Resolved> {
        self.get(id)?;
        Some(Resolved {
            port: self.nearest(id, |own| own.port, DEFAULT_PORT),
            user: self.nearest(id, |own| own.user.clone().map(not_empty), None),
            auth: self.nearest(id, |own| own.auth, AuthKind::Password),
            key_files: self.nearest(id, |own| own.key_files.clone(), Vec::new()),
            password: self.nearest(id, |own| own.password.map(Secret::from), Secret::Ask),
            passphrase: self.passphrase(id),
            login_command: self.nearest(id, |own| own.login_command.clone().map(not_empty), None),
            keepalive_secs: self.nearest(id, |own| own.keepalive_secs, DEFAULT_KEEPALIVE_SECS),
        })
    }

    fn nearest<T>(&self, id: NodeId, own: impl Fn(&Props) -> Option<T>, default: T) -> Sourced<T> {
        let found = self
            .path(id)
            .find_map(|node| Some((own(&node.own)?, source(node, id))));
        let (value, from) = found.unwrap_or((default, Source::Default));
        Sourced { value, from }
    }

    /// Of the node that gives the key: another passphrase does not open that key.
    fn passphrase(&self, id: NodeId) -> Sourced<Secret> {
        let with_key = self.path(id).find(|node| node.own.key_files.is_some());
        match with_key.and_then(|node| Some((node.own.passphrase?, source(node, id)))) {
            Some((value, from)) => Sourced {
                value: value.into(),
                from,
            },
            None => Sourced {
                value: Secret::Ask,
                from: Source::Default,
            },
        }
    }
}

fn source(node: &Node, asked: NodeId) -> Source {
    if node.id == asked {
        Source::Own
    } else {
        Source::Folder(node.id)
    }
}

fn not_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

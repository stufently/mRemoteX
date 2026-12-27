//! One command on a copy of the tree. The document gets the copy if nothing failed.

mod duplicate;

use secrecy::{ExposeSecret, SecretString};

use super::{CommandError, SecretKind};
use crate::address::{clean_host, clean_line, clean_name, is_control_or_break};
use crate::document::{Document, Secrets};
use crate::props::{Props, SecretId, SecretSource};
use crate::tree::{MAX_DEPTH, MAX_TEXT_BYTES, Node, NodeId, NodeKind, Protocol, Tree};

const MAX_SECRET_BYTES: usize = 4096;

pub(super) struct Edit<'a> {
    tree: Tree,
    secrets: &'a Secrets,
    added: Vec<(SecretId, SecretString)>,
}

impl<'a> Edit<'a> {
    pub(super) fn new(document: &'a Document) -> Self {
        Self {
            tree: document.tree.clone(),
            secrets: &document.secrets,
            added: Vec::new(),
        }
    }

    pub(super) fn finish(self) -> (Tree, Vec<(SecretId, SecretString)>) {
        (self.tree, self.added)
    }

    pub(super) fn add_folder(
        &mut self,
        parent: Option<NodeId>,
        name: &str,
    ) -> Result<NodeId, CommandError> {
        self.add(parent, name, NodeKind::Folder)
    }

    pub(super) fn add_server(
        &mut self,
        parent: Option<NodeId>,
        name: &str,
        host: &str,
    ) -> Result<NodeId, CommandError> {
        let host = clean_host(host).ok_or(CommandError::BadHost);
        let protocol = Protocol::Ssh;
        self.add(
            parent,
            name,
            NodeKind::Server {
                protocol,
                host: host?,
            },
        )
    }

    fn add(
        &mut self,
        parent: Option<NodeId>,
        name: &str,
        kind: NodeKind,
    ) -> Result<NodeId, CommandError> {
        self.check_place(parent, 1)?;
        let node = Node {
            id: NodeId::random(),
            parent,
            name: clean_name(name).ok_or(CommandError::EmptyName)?,
            kind,
            description: String::new(),
            origin: None,
            own: Props::default(),
        };
        let id = node.id;
        self.tree.insert(node, usize::MAX);
        Ok(id)
    }

    pub(super) fn rename(&mut self, id: NodeId, name: &str) -> Result<(), CommandError> {
        let node = self.node(id)?;
        node.name = clean_name(name).ok_or(CommandError::EmptyName)?;
        Ok(())
    }

    pub(super) fn set_host(&mut self, id: NodeId, new: &str) -> Result<(), CommandError> {
        let NodeKind::Server { host, .. } = &mut self.node(id)?.kind else {
            return Err(CommandError::NoSuchNode);
        };
        *host = clean_host(new).ok_or(CommandError::BadHost)?;
        Ok(())
    }

    pub(super) fn set_description(&mut self, id: NodeId, text: &str) -> Result<(), CommandError> {
        let node = self.node(id)?;
        let line = clean_line(text);
        if line.len() > MAX_TEXT_BYTES {
            return Err(CommandError::BadDescription);
        }
        node.description = line;
        Ok(())
    }

    pub(super) fn set_props(&mut self, id: NodeId, props: Props) -> Result<(), CommandError> {
        let node = self.node(id)?;
        if props.port == Some(0) {
            return Err(CommandError::BadPort);
        }
        for (new, old) in [
            (props.password, node.own.password),
            (props.passphrase, node.own.passphrase),
        ] {
            if matches!(new, Some(SecretSource::Saved(_))) && new != old {
                return Err(CommandError::UnknownSecret);
            }
        }
        node.own = props;
        Ok(())
    }

    pub(super) fn set_secret(
        &mut self,
        id: NodeId,
        kind: SecretKind,
        value: Option<SecretString>,
    ) -> Result<(), CommandError> {
        let own = &mut self.node(id)?.own;
        let source = match kind {
            SecretKind::Password => &mut own.password,
            SecretKind::Passphrase => &mut own.passphrase,
        };
        let Some(value) = value else {
            *source = None;
            return Ok(());
        };
        if !can_be_saved(&value) {
            return Err(CommandError::BadPassword);
        }
        let secret = SecretId::random();
        *source = Some(SecretSource::Saved(secret));
        self.added.push((secret, value));
        Ok(())
    }

    pub(super) fn remove(&mut self, id: NodeId) -> Result<(), CommandError> {
        self.node(id)?;
        self.tree.remove(id);
        Ok(())
    }

    pub(super) fn relocate(
        &mut self,
        id: NodeId,
        parent: Option<NodeId>,
        index: usize,
    ) -> Result<(), CommandError> {
        self.node(id)?;
        let branch = self.tree.branch(id);
        if parent.is_some_and(|parent| branch.contains(&parent)) {
            return Err(CommandError::IntoItself);
        }
        let above = self.tree.depth(id) - 1;
        let deepest = branch.iter().map(|&id| self.tree.depth(id)).max();
        self.check_place(parent, deepest.unwrap_or(above) - above)?;
        self.tree.relocate(id, parent, index);
        Ok(())
    }

    /// Can a branch with so many levels be put there?
    fn check_place(&self, parent: Option<NodeId>, levels: usize) -> Result<(), CommandError> {
        let Some(parent) = parent else {
            return Ok(());
        };
        let folder = self.tree.get(parent).ok_or(CommandError::NoSuchNode)?;
        if folder.kind != NodeKind::Folder {
            return Err(CommandError::ParentIsServer);
        }
        if self.tree.depth(parent) + levels > MAX_DEPTH {
            return Err(CommandError::TooDeep);
        }
        Ok(())
    }

    fn node(&mut self, id: NodeId) -> Result<&mut Node, CommandError> {
        self.tree.get_mut(id).ok_or(CommandError::NoSuchNode)
    }
}

/// One line without control characters. So a copied password never needs the preview of
/// a paste, which would show it.
fn can_be_saved(value: &SecretString) -> bool {
    let value = value.expose_secret();
    value.len() <= MAX_SECRET_BYTES && !value.contains(is_control_or_break)
}

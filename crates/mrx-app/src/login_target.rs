//! Where a login goes. A typed password is saved only for the login it was typed for.

use std::path::{Path, PathBuf};

use mrx_core::{AuthKind, Document, NodeId, NodeKind, SecretKind, Source};

/// A server of the tree as it was when the login began.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub server: NodeId,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: AuthKind,
    /// The first key file. A saved passphrase belongs to no other.
    key: Option<Key>,
}

#[derive(Clone, PartialEq, Eq)]
struct Key {
    path: PathBuf,
    /// The server or the folder that gives the key.
    owner: NodeId,
}

impl Target {
    /// None: there is no such server.
    pub fn of(document: &Document, server: NodeId) -> Option<Self> {
        let NodeKind::Server { host, .. } = &document.tree.get(server)?.kind else {
            return None;
        };
        let settings = document.tree.resolve(server)?;
        let owner = match settings.key_files.from {
            Source::Own => Some(server),
            Source::Folder(folder) => Some(folder),
            Source::Default => None,
        };
        let path = settings.key_files.value.into_iter().next();
        Some(Self {
            server,
            host: host.clone(),
            port: settings.port.value,
            user: settings.user.value.unwrap_or_default(),
            auth: settings.auth.value,
            key: path.zip(owner).map(|(path, owner)| Key { path, owner }),
        })
    }

    pub fn has_key(&self, path: &Path) -> bool {
        self.key.as_ref().is_some_and(|key| key.path == path)
    }

    /// The node that gets the secret: the server its password, the owner of a key the
    /// passphrase. None: something else has become of the server since this login began.
    pub fn owner(&self, kind: SecretKind, document: &Document) -> Option<NodeId> {
        let now = Self::of(document, self.server)?;
        let login = |target: &Self| (target.host.clone(), target.port, target.user.clone());
        if login(self) != login(&now) {
            return None;
        }
        match kind {
            SecretKind::Password => Some(self.server),
            SecretKind::Passphrase if self.key == now.key => self.key.as_ref().map(|key| key.owner),
            SecretKind::Passphrase => None,
        }
    }
}

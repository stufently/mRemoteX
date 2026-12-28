//! Where a login goes. A typed password is saved only for the login it was typed for.

use std::path::{Path, PathBuf};

use mrx_core::{Account, AuthKind, Document, NodeId, NodeKind, SecretKind, SecretSource, Source};
use secrecy::{ExposeSecret as _, SecretString};

/// A server of the tree as it was when the login began.
#[derive(Clone)]
pub struct Target {
    pub server: NodeId,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: AuthKind,
    /// The first key file. A saved passphrase belongs to no other.
    key: Option<Key>,
    password: Own,
    /// Of the owner of the key.
    passphrase: Own,
}

/// What a node itself says about a secret. No `Debug`.
#[derive(Clone, Default)]
struct Own {
    source: Option<SecretSource>,
    value: Option<SecretString>,
}

impl Own {
    fn of(document: &Document, node: NodeId, kind: SecretKind) -> Self {
        let source = document.tree.get(node).and_then(|node| match kind {
            SecretKind::Password => node.own.password,
            SecretKind::Passphrase => node.own.passphrase,
        });
        let value = match source {
            Some(SecretSource::Saved(id)) => document.secrets.get(id).cloned(),
            Some(SecretSource::Ask) | None => None,
        };
        Self { source, value }
    }

    fn has(&self, value: &SecretString) -> bool {
        let own = self.value.as_ref();
        own.is_some_and(|own| own.expose_secret() == value.expose_secret())
    }

    fn is(&self, other: &Self) -> bool {
        let same_value = match &other.value {
            Some(value) => self.has(value),
            None => self.value.is_none(),
        };
        self.source == other.source && same_value
    }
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
            password: Own::of(document, server, SecretKind::Password),
            passphrase: owner
                .map(|owner| Own::of(document, owner, SecretKind::Passphrase))
                .unwrap_or_default(),
            key: path.zip(owner).map(|(path, owner)| Key { path, owner }),
        })
    }

    pub fn account(&self) -> Account {
        Account {
            host: self.host.clone(),
            port: self.port,
            user: self.user.clone(),
        }
    }

    pub fn has_key(&self, path: &Path) -> bool {
        self.key.as_ref().is_some_and(|key| key.path == path)
    }

    /// The node that gets the secret: the server its password, the owner of a key the
    /// passphrase. None: something else has become of the server or of its secret since this
    /// login began. It is no change if another login has saved the same `value`.
    pub fn owner(
        &self,
        kind: SecretKind,
        value: &SecretString,
        document: &Document,
    ) -> Option<NodeId> {
        let now = Self::of(document, self.server)?;
        let login = |target: &Self| (target.host.clone(), target.port, target.user.clone());
        if login(self) != login(&now) {
            return None;
        }
        let (owner, began, now) = match kind {
            SecretKind::Password => (self.server, &self.password, &now.password),
            SecretKind::Passphrase if self.key == now.key => {
                (self.key.as_ref()?.owner, &self.passphrase, &now.passphrase)
            }
            SecretKind::Passphrase => return None,
        };
        (now.is(began) || now.has(value)).then_some(owner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_value_in_the_same_place_is_a_change() {
        let own = |value: Option<&str>| Own {
            source: Some(SecretSource::Ask),
            value: value.map(Into::into),
        };
        assert!(own(Some("a")).is(&own(Some("a"))) && own(None).is(&own(None)));
        for (now, began) in [(Some("a"), Some("b")), (Some("a"), None), (None, Some("a"))] {
            assert!(!own(now).is(&own(began)), "{now:?} {began:?}");
        }
    }
}

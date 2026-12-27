//! The one rule for saved passwords and keys: they do not go to another address, port or
//! user, and a server does not begin to use another one, before somebody agrees.

use std::path::PathBuf;

use crate::props::{AuthKind, Secret};
use crate::tree::{NodeId, NodeKind, Tree};

#[derive(PartialEq)]
struct Login<'a> {
    host: &'a str,
    port: u16,
    user: Option<String>,
    with: With,
}

/// Only what goes into the login: with a key nothing takes the saved password, and with a password
/// nothing reads the keys. The other way counts from the moment when a server changes to it.
#[derive(PartialEq)]
enum With {
    Password(Secret),
    Keys {
        files: Vec<PathBuf>,
        passphrase: Secret,
    },
}

impl<'a> Login<'a> {
    /// None for a folder.
    fn of(tree: &'a Tree, id: NodeId) -> Option<Self> {
        let NodeKind::Server { host, .. } = &tree.get(id)?.kind else {
            return None;
        };
        let settings = tree.resolve(id)?;
        Some(Self {
            host,
            port: settings.port.value,
            user: settings.user.value,
            with: match settings.auth.value {
                AuthKind::Password => With::Password(settings.password.value),
                AuthKind::KeyFile => With::Keys {
                    files: settings.key_files.value,
                    passphrase: settings.passphrase.value,
                },
            },
        })
    }

    /// Without a saved password or a key the login window shows the server and the user
    /// anyway. A key without a saved passphrase counts: it may not need one.
    fn asks_nobody(&self) -> bool {
        match &self.with {
            With::Password(password) => *password != Secret::Ask,
            With::Keys { files, .. } => !files.is_empty(),
        }
    }
}

/// Servers in the branch of `changed` that would log in differently and without a
/// question, in the order of the window.
pub(crate) fn changed_logins(before: &Tree, after: &Tree, changed: NodeId) -> Vec<NodeId> {
    let mut servers = after.branch(changed);
    servers.retain(|&id| {
        Login::of(after, id)
            .is_some_and(|new| new.asks_nobody() && Login::of(before, id) != Some(new))
    });
    servers
}

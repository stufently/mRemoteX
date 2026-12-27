//! A new server logs in exactly as in the file, and a known one gets a password only for
//! the login that it had there. A new folder with a password keeps its user. All are compared
//! with what the tree really gives.

use super::super::Edit;
use super::Row;
use crate::import::{Expect, ExpectedPassword, ImportOptions};
use crate::props::{AuthKind, Secret, SecretSource, Source};
use crate::tree::{NodeId, NodeKind};

impl Edit<'_> {
    /// The password of a new folder is for the user that it has in the file. A server that
    /// somebody makes in the folder later must not send it for another one.
    pub(super) fn keep_user(&mut self, id: NodeId, row: &Row) {
        if row.kind != NodeKind::Folder || row.node.password.is_none() {
            return;
        }
        let now = self.tree.resolve(id).and_then(|now| now.user.value);
        if now.as_deref() != row.user
            && let Some(node) = self.tree.get_mut(id)
        {
            node.own.user = Some(row.user.unwrap_or_default().to_owned());
        }
    }

    /// Writes to the new node itself what its folders would give differently.
    /// `is_for_other`: the folder of its password has another user now than in the file.
    /// True: the password of a folder was kept away for that, or because it is another one.
    pub(super) fn match_login(
        &mut self,
        id: NodeId,
        row: &Row,
        password_from: Option<NodeId>,
        is_for_other: bool,
        options: ImportOptions,
    ) -> bool {
        let (Some(expects), Some(now)) = (&row.node.expects, self.tree.resolve(id)) else {
            return false;
        };
        let Some(node) = self.tree.get_mut(id) else {
            return false;
        };
        let own = &mut node.own;
        if matches!(node.kind, NodeKind::Server { .. }) {
            if let Expect::Exactly(port) = expects.port
                && now.port.value != port
            {
                own.port = Some(port);
            }
            if let Expect::Exactly(user) = &expects.user
                && now.user.value.as_deref() != not_empty(user)
            {
                own.user = Some(user.clone().unwrap_or_default());
            }
            let command = expects.command.clone().filter(|_| options.commands);
            if now.login_command.value.as_deref() != not_empty(&command) {
                own.login_command = Some(command.unwrap_or_default());
            }
        }
        let from_folder = matches!(expects.password, ExpectedPassword::Folder(_));
        // The password of a folder is for the user of that folder, also one that somebody
        // saves there later. Otherwise a password that is asked for is never the wrong one.
        let is_right = !is_for_other
            && (now.password.value == Secret::Ask
                || match expects.password {
                    ExpectedPassword::Own => now.password.from == Source::Own,
                    ExpectedPassword::Ask => false,
                    ExpectedPassword::Folder(_) => {
                        password_from.is_some_and(|id| now.password.from == Source::Folder(id))
                    }
                });
        if !is_right {
            own.password = Some(SecretSource::Ask);
        }
        // Whoever has a password in the file uses it, not the key of a folder, but only if it
        // has come. This does not need the word of the list.
        let is_server = matches!(node.kind, NodeKind::Server { .. });
        if is_server && expects.password != ExpectedPassword::Ask {
            let has_come = is_right && now.password.value != Secret::Ask;
            own.auth = match own.auth {
                None | Some(AuthKind::Password) => has_come.then_some(AuthKind::Password),
                Some(AuthKind::KeyFile) => Some(AuthKind::KeyFile),
            };
        }
        !is_right && from_folder
    }

    /// Gives a known node the password of the file if it asks for one now and is still the
    /// same: address, port and user. Never a folder: others would get it, too.
    pub(super) fn fill(&mut self, id: NodeId, row: &Row) -> bool {
        if !self.can_be_filled(id, row).unwrap_or(false) {
            return false;
        }
        let password = self.new_password(row);
        let Some(node) = self.tree.get_mut(id) else {
            return false;
        };
        node.own.password = password;
        // As at the first import with passwords: a key that the folder gets later does not
        // take over.
        if matches!(node.kind, NodeKind::Server { .. }) {
            node.own.auth = Some(AuthKind::Password);
        }
        true
    }

    fn can_be_filled(&self, id: NodeId, row: &Row) -> Option<bool> {
        let expects = row.node.expects.as_ref()?;
        row.node.password.as_ref()?;
        let (node, now) = (self.tree.get(id)?, self.tree.resolve(id)?);
        let uses_password = match node.kind {
            NodeKind::Folder => false,
            NodeKind::Server { .. } => now.auth.value == AuthKind::Password,
            NodeKind::Foreign { .. } => true,
        };
        let is_same_user = match &expects.user {
            Expect::Exactly(user) => now.user.value.as_deref() == not_empty(user),
            Expect::FromFolder => false,
        };
        Some(
            uses_password
                && node.kind == row.kind
                && now.password.value == Secret::Ask
                && expects.port == Expect::Exactly(now.port.value)
                && is_same_user,
        )
    }
}

/// An empty text in the file means the same as none.
pub(super) fn not_empty(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.is_empty())
}

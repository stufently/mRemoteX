//! What was found in a file. It is complete without the saved passwords, and they can come
//! later and go again without reading the file once more.

use std::collections::BTreeSet;

use mrx_core::{AuthKind, ExpectedPassword, Import, ImportNode, NodeKind, Origin, can_be_saved};
use secrecy::{ExposeSecret, SecretString};

use crate::note::Note;

pub struct Contents {
    /// Every node with a password in the file asks for it until `set_passwords`.
    pub import: Import,
    pub notes: Vec<Note>,
    /// The number of a node in `import` and its password as the file has it, encrypted.
    pub passwords: Vec<(usize, String)>,
}

impl Contents {
    /// Puts in the decrypted passwords and nothing else that was put in before. A server
    /// logs in with a password only if it really has one, its own or the one of its folder:
    /// otherwise the key of a folder counts. Gives back the nodes whose password cannot be
    /// saved. They ask, as do those with an empty one.
    #[must_use]
    pub fn set_passwords(
        &mut self,
        values: impl IntoIterator<Item = (usize, SecretString)>,
    ) -> Vec<usize> {
        self.forget_passwords();
        let mut refused = Vec::new();
        let expected: BTreeSet<usize> = self.passwords.iter().map(|(number, _)| *number).collect();
        for (number, value) in values {
            if !expected.contains(&number) {
                continue;
            }
            if !can_be_saved(&value) {
                refused.push(number);
            } else if !value.expose_secret().is_empty() {
                self.import.nodes[number].password = Some(value);
            }
        }
        let nodes = self.import.nodes.iter();
        let with_password: BTreeSet<Origin> = nodes
            .filter(|node| node.password.is_some())
            .map(|node| node.origin.clone())
            .collect();
        for node in &mut self.import.nodes {
            let has_password = match password_of(node) {
                Some(ExpectedPassword::Own) => node.password.is_some(),
                Some(ExpectedPassword::Folder(folder)) => with_password.contains(folder),
                Some(ExpectedPassword::Ask) | None => false,
            };
            if has_password && is_server(node) {
                node.own.auth = Some(AuthKind::Password);
            }
        }
        refused
    }

    /// Back to a list without passwords.
    pub fn forget_passwords(&mut self) {
        for node in &mut self.import.nodes {
            node.password = None;
            let from_file = matches!(
                password_of(node),
                Some(ExpectedPassword::Own | ExpectedPassword::Folder(_))
            );
            if from_file && is_server(node) {
                node.own.auth = None;
            }
        }
    }
}

fn password_of(node: &ImportNode) -> Option<&ExpectedPassword> {
    node.expects.as_ref().map(|expects| &expects.password)
}

fn is_server(node: &ImportNode) -> bool {
    matches!(node.kind, NodeKind::Server { .. })
}

//! What was found in a file. It is complete without the saved passwords, and they can come
//! later and go again without reading the file once more.

use std::collections::BTreeSet;

use mrx_core::{Import, can_be_saved};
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
    /// Puts in the decrypted passwords and takes out those that were put in before. The
    /// import itself lets a server log in with a password if it gets one. Gives back the
    /// nodes whose password cannot be saved. They ask, as do those with an empty one.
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
        refused
    }

    /// Back to a list without passwords.
    pub fn forget_passwords(&mut self) {
        for node in &mut self.import.nodes {
            node.password = None;
        }
    }
}

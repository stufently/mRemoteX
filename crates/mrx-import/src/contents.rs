//! What was found in a file. It is complete without the saved passwords, and they can come
//! later and go again without reading the file once more.

use std::collections::BTreeSet;

use mrx_core::{Import, can_be_saved};
use secrecy::{ExposeSecret, SecretString};

use crate::mremoteng::FileKey;
use crate::note::{Note, NoteKind};
use crate::parallel::{Cancelled, in_parallel};

pub struct Contents {
    /// Every node with a password in the file asks for it until `set_passwords`.
    pub import: Import,
    pub notes: Vec<Note>,
    /// The number of a node in `import` and its password as the file has it, encrypted.
    pub passwords: Vec<(usize, String)>,
    /// How many names `read_passwords` has put at the end of the note about passwords.
    noted: usize,
}

impl Contents {
    pub(crate) fn new(import: Import, notes: Vec<Note>, passwords: Vec<(usize, String)>) -> Self {
        Self {
            import,
            notes,
            passwords,
            noted: 0,
        }
    }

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

    /// Decrypts the passwords and puts them in. Those that cannot be read or saved go into a
    /// note. The key must be the one of the same file.
    ///
    /// This can take hours: 15,000 passwords with a second of work for each. `go_on` hears
    /// how many are done out of how many, in this order and never twice at a time, but from
    /// any thread. After a false only the passwords in work are finished, one for each
    /// processor, and nothing has changed here.
    pub fn read_passwords(
        &mut self,
        key: &FileKey,
        go_on: &(dyn Fn(usize, usize) -> bool + Sync),
    ) -> Result<(), Cancelled> {
        let decrypt = |place: usize| key.decrypt_password(&self.passwords[place].1);
        let values = in_parallel(self.passwords.len(), go_on, decrypt)?;
        let (mut good, mut bad) = (Vec::new(), Vec::new());
        for (&(number, _), value) in self.passwords.iter().zip(values) {
            match value {
                Some(value) => good.push((number, value)),
                None => bad.push(number),
            }
        }
        bad.extend(self.set_passwords(good));
        bad.sort_unstable();
        self.note(&bad);
        Ok(())
    }

    fn note(&mut self, bad: &[usize]) {
        if bad.is_empty() {
            return;
        }
        self.noted = bad.len();
        let names = bad.iter();
        let names = names.map(|&number| self.import.nodes[number].name.clone());
        let is_same = |note: &&mut Note| note.kind == NoteKind::BadPassword;
        if let Some(note) = self.notes.iter_mut().find(is_same) {
            note.names.extend(names);
        } else {
            let names = names.collect();
            let kind = NoteKind::BadPassword;
            self.notes.push(Note {
                kind,
                names,
                times: 0,
            });
        }
    }

    /// Back to a list without passwords, and without a word about them.
    pub fn forget_passwords(&mut self) {
        for node in &mut self.import.nodes {
            node.password = None;
        }
        let noted = std::mem::take(&mut self.noted);
        self.notes.retain_mut(|note| {
            if note.kind != NoteKind::BadPassword || noted == 0 {
                return true;
            }
            note.names.truncate(note.names.len().saturating_sub(noted));
            !note.names.is_empty()
        });
    }
}

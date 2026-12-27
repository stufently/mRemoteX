//! What a person was asked about.

use std::fmt;
use std::io;

use crate::disk::{Disk, Erased, Fingerprint};

/// A file in a question: may it be deleted? The answer counts only for what was in the file when
/// the list was made.
#[derive(Clone, PartialEq, Eq)]
pub struct ShownFile {
    name: String,
    /// None: it cannot be read, so nobody knows what the answer is about.
    content: Option<Fingerprint>,
}

impl ShownFile {
    pub(crate) fn new(name: String, content: Option<Fingerprint>) -> Self {
        Self { name, content }
    }

    /// None: there is nothing in it.
    pub(crate) fn find(disk: &dyn Disk, name: String) -> Option<Self> {
        let content = match disk.fingerprint(&name) {
            Ok(None) => return None,
            Ok(content) => content,
            Err(_) => None,
        };
        Some(Self { name, content })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// If not, nobody can agree to delete it.
    pub fn is_readable(&self) -> bool {
        self.content.is_some()
    }

    /// Only what was shown. See `Disk::erase_if`.
    pub(crate) fn erase(&self, disk: &mut dyn Disk) -> io::Result<Option<Erased>> {
        match &self.content {
            None => Ok(None),
            content => disk.erase_if(&self.name, content.as_ref()),
        }
    }
}

/// Only the name: this can get into a log.
impl fmt::Debug for ShownFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(f)
    }
}

/// `now`, if a person has agreed to delete all of it. Otherwise the names of the others.
pub(crate) fn agreed(
    now: Vec<ShownFile>,
    delete: &[ShownFile],
) -> Result<Vec<ShownFile>, Vec<String>> {
    let is_agreed = |file: &ShownFile| file.content.is_some() && delete.contains(file);
    let others: Vec<_> = now.iter().filter(|file| !is_agreed(file)).collect();
    if others.is_empty() {
        return Ok(now);
    }
    Err(others.into_iter().map(|file| file.name.clone()).collect())
}

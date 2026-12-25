//! The data folder: opening it, saving, and what to do when a file is not as expected.
//!
//! Without a master password the tree and the passwords are in two files. The tree names
//! passwords by numbers that are never used again, and `secrets.mrx` is written first, with
//! the passwords of the new tree and of the one on the disk. So an old address never gets a
//! new password, wherever the program stops.

mod aside;
mod load;
mod open;
mod outside;
mod recovery;
mod save;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;

use mrx_core::{Document, HostRecord, NodeId, SecretKind, Secrets, SessionState, Tree};

use crate::container::{DataKey, KeySlot};
use crate::disk::{Disk, Leftovers};
use crate::files::DataFile;
use crate::lock::FolderLock;
use crate::protect::{KeyProtector, ProtectError};
pub use open::{open, open_on};
pub use recovery::Recovery;

pub enum Opened {
    Ready(Box<Store>, Document, Vec<Warning>),
    /// There is a master password, or there was one: `vault.mrx` can also be damaged or
    /// missing. The open files next to it were not read.
    Locked(Box<LockedStore>),
    Problem(Box<Recovery>),
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("another program uses the data folder")]
    InUse { pid: Option<u32> },
    /// Nothing was written: only the newer program knows how.
    #[error("{} is from a newer version of the program (format {version})", file.name())]
    Newer { file: DataFile, version: u32 },
    #[error("{} cannot be used: {_1}", _0.name())]
    Io(DataFile, #[source] io::Error),
    /// The folder cannot be created or locked. No data file is to blame.
    #[error("the data folder cannot be used: {0}")]
    Folder(#[source] io::Error),
}

/// Only for the open files. `vault.mrx` is opened as `Locked`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    /// Also if the file is missing and its previous copy is damaged.
    Damaged { file: DataFile, previous_copy: bool },
    /// There is no file, but its previous copy is good.
    Missing { file: DataFile },
}

/// The texts are names of files in the folder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Warning {
    /// Another computer or account has saved the passwords, or the system refuses.
    SecretsUnreadable,
    /// The tree says "saved", but there is nothing. The same as a password to ask for.
    SecretMissing(NodeId, SecretKind),
    NotDeleted(String),
    OpenFileLeft(String),
    /// The content is still somewhere else.
    LinkRemoved(String),
}

/// What is saved together. The rest stays as it was written last.
pub enum Part {
    Connections { tree: Tree, secrets: Secrets },
    KnownHosts(Vec<HostRecord>),
    Session(SessionState),
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{} cannot be written: {_1}", _0.name())]
    Io(DataFile, #[source] io::Error),
    /// Nothing was written. A `vault.mrx` that has appeared is also such a change: it
    /// would hide the open files at the next start.
    #[error("another program has changed {}", _0.name())]
    ChangedOutside(DataFile),
    #[error("{} would be too large", _0.name())]
    TooLarge(DataFile),
    #[error("nothing can be saved until the program is started again")]
    RestartNeeded,
    #[error("the saved passwords cannot be read, so no new one can be added")]
    SecretsUnreadable,
    #[error(transparent)]
    Protect(ProtectError),
}

/// Keeps what was written last. An error while writing does not change that.
pub struct Store {
    folder: Folder,
    /// `secrets` can have more than the tree needs: also what the tree before it needed.
    written: Document,
    /// The bytes of each file. No entry: there is no such file.
    files: BTreeMap<DataFile, Vec<u8>>,
    /// What an error interrupted. It can be in place all the same.
    attempts: BTreeMap<DataFile, (Vec<u8>, Value)>,
    secrets_key: SecretsKey,
}

/// `vault.mrx` before the password.
pub struct LockedStore {
    #[expect(
        dead_code,
        reason = "keeps the folder locked, and is read to unlock it"
    )]
    folder: Folder,
    #[expect(dead_code, reason = "shown when the password was right")]
    warnings: Vec<Warning>,
}

/// The folder, for this program only.
struct Folder {
    disk: Box<dyn Disk>,
    protector: Arc<dyn KeyProtector>,
    /// None: a disk for tests.
    _lock: Option<FolderLock>,
}

/// What one file holds.
enum Value {
    Tree(Tree),
    Secrets(Secrets),
    KnownHosts(Vec<HostRecord>),
    Session(SessionState),
}

enum SecretsKey {
    /// Nothing was saved yet.
    None,
    Open(KeySlot, DataKey),
    /// `secrets.mrx` must stay as it is.
    Unreadable,
}

fn add_leftovers(warnings: &mut Vec<Warning>, left: Leftovers) {
    warnings.extend(left.links.into_iter().map(Warning::LinkRemoved));
    warnings.extend(left.not_erased.into_iter().map(Warning::NotDeleted));
}

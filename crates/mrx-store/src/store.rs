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
mod read;
mod recovery;
mod save;
mod seal;
#[cfg(test)]
mod tests;
mod used;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;

use mrx_core::{Document, HostRecord, NodeId, SecretKind, Secrets, SessionState, Tree};

use crate::container::{DataKey, KeySlot};
use crate::disk::{Disk, Leftovers};
use crate::files::DataFile;
use crate::leftovers::Contents;
use crate::lock::FolderLock;
use crate::master::{Asked, Vault};
use crate::protect::{KeyProtector, ProtectError};
pub(crate) use aside::{exists, free_name, set_aside};
pub(crate) use load::{Loaded, load_vault, read_vault, vault_has_copy};
pub(crate) use open::{clean_up, open_locked, reopen};
pub use open::{open, open_on};
pub(crate) use read::{Read, read_files};
pub use recovery::Recovery;
pub(crate) use recovery::Seen;
pub(crate) use save::ready;
pub(crate) use seal::{new_key, seal_failed};
pub(crate) use used::{missing_secrets, used};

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
    /// There is a master password, but this file can still be read without it.
    OpenFileLeft(String),
    /// Turning the master password off has failed and has left these. See
    /// `MasterError::StillOpen`.
    StillOpen(Vec<String>),
    /// The master password was set or changed, but a former one still opens this file.
    OldPasswordLeft(String),
    /// The content is still somewhere else.
    LinkRemoved(String),
    /// The default settings count. The next save of the settings keeps the file under another
    /// name.
    SettingsDamaged,
    /// The default settings count, and none are saved.
    SettingsNewer,
    /// The same, for this reason of the system.
    SettingsUnreadable(String),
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
    pub(crate) folder: Folder,
    /// Without a master password `secrets` can have more than the tree needs: also what the
    /// tree before it needed.
    pub(crate) written: Document,
    /// The bytes of each file. No entry: there is no such file.
    pub(crate) files: BTreeMap<DataFile, Vec<u8>>,
    /// What an error interrupted. It can be in place all the same.
    pub(crate) attempts: BTreeMap<DataFile, (Vec<u8>, Value)>,
    pub(crate) secrets_key: SecretsKey,
    /// Some: there is a master password, and `vault.mrx` is the only file.
    pub(crate) vault: Option<Vault>,
    /// The version of the connections in `files`, if it is an older one: the first write keeps
    /// that file.
    pub(crate) older: Option<u32>,
    /// The next start can find a vault that this store does not go on with.
    pub(crate) restart_needed: bool,
}

/// `vault.mrx` before the password.
pub struct LockedStore {
    pub(crate) folder: Folder,
    /// Shown when the password was right.
    pub(crate) warnings: Vec<Warning>,
    /// The damage, and what it was found in.
    pub(crate) problem: Option<(Problem, [Seen; 3])>,
    /// What the last `Conflict` was about.
    pub(crate) asked: Option<Asked>,
    /// The open files that a person has seen, for `start_over`.
    pub(crate) shown: RefCell<Contents>,
}

/// The folder, for this program only.
pub(crate) struct Folder {
    pub(crate) disk: Box<dyn Disk>,
    protector: Arc<dyn KeyProtector>,
    /// None: a disk for tests.
    _lock: Option<FolderLock>,
}

/// What one file holds.
pub(crate) enum Value {
    Tree(Tree),
    Secrets(Secrets),
    KnownHosts(Vec<HostRecord>),
    Session(SessionState),
    /// The vault.
    All(Box<Document>),
}

pub(crate) enum SecretsKey {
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

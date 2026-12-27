//! The master password: turning it on, unlocking, changing it, turning it off, and starting
//! over without it.
//!
//! `vault.mrx` alone says whether there is a master password. Every transition has one step
//! after which the new state counts. Before it the old files are complete, after it the new
//! ones are, and only then the old ones go.

mod change;
mod copy;
mod failure;
mod put_aside;
mod resolve;
mod start_over;
mod steps;
mod turn_off;
mod turn_on;
mod unlock;
mod vault;

use std::io;

use crate::container::{SealError, UnlockError};
use crate::files::DataFile;
use crate::leftovers::{ExtraFiles, extra_files};
use crate::store::{Store, StoreError};
pub use failure::{UnlockFailure, VaultDamage};
pub(crate) use resolve::Asked;
pub(crate) use vault::Vault;

/// The answer to `UnlockFailure::Conflict`. The other files stay as `….outside-<time>`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    /// There is no master password any more.
    OpenFiles,
    /// What is put away can still be read without the password.
    Vault,
}

const MIN_CHARACTERS: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum MasterError {
    #[error("the master password needs at least {MIN_CHARACTERS} characters")]
    TooShort,
    #[error("the master password is wrong")]
    WrongPassword,
    /// Nothing was changed: the former password would still open everything.
    #[error("the new master password is the same as the old one")]
    SamePassword,
    /// They would not get into the vault.
    #[error("the saved passwords cannot be read")]
    SecretsUnreadable,
    #[error("not enough memory for the key")]
    NoMemory,
    /// These files would stay readable, and nobody agreed to delete what is in them now. The
    /// password is as before. If one has changed at the last moment, others that a person has
    /// agreed to delete can be gone already.
    #[error("some files would stay readable: {}", .0.join(", "))]
    FilesLeft(Vec<String>),
    /// Turning off has failed for this reason, and so has taking back what it had written: these
    /// open files are still there. The next unlock erases them if nothing else changes.
    #[error("{reason}; still not encrypted: {}", files.join(", "))]
    StillOpen {
        reason: Box<MasterError>,
        files: Vec<String>,
    },
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<UnlockError> for MasterError {
    fn from(error: UnlockError) -> Self {
        match error {
            UnlockError::WrongPassword => Self::WrongPassword,
            UnlockError::NoMemory => Self::NoMemory,
        }
    }
}

impl From<SealError> for MasterError {
    fn from(error: SealError) -> Self {
        match error {
            SealError::NoMemory => Self::NoMemory,
            SealError::TooLarge => StoreError::TooLarge(DataFile::Vault).into(),
            error => failed(io::Error::other(error)),
        }
    }
}

fn no_master_password() -> MasterError {
    let text = "there is no master password";
    failed(io::Error::new(io::ErrorKind::InvalidInput, text))
}

fn failed(error: io::Error) -> MasterError {
    StoreError::Io(DataFile::Vault, error).into()
}

impl Store {
    pub fn has_master_password(&self) -> bool {
        self.vault.is_some()
    }

    /// Files under other names. To show before the master password is turned on or changed.
    pub fn extra_files(&self) -> io::Result<ExtraFiles> {
        extra_files(self.folder.disk.as_ref())
    }
}

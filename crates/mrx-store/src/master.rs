//! The master password: turning it on, and unlocking.
//!
//! `vault.mrx` alone says whether there is a master password. Turning it on is one rename.
//! Before it the open files are complete, after it the vault is, and only then they go.

mod turn_on;
mod unlock;
mod vault;

use std::io;

use crate::container::SealError;
use crate::files::DataFile;
use crate::leftovers::{ExtraFiles, extra_files};
use crate::store::{Store, StoreError};
pub use unlock::{UnlockFailure, VaultDamage};
pub(crate) use vault::Vault;

const MIN_CHARACTERS: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum MasterError {
    #[error("the master password needs at least {MIN_CHARACTERS} characters")]
    TooShort,
    #[error("the master password is wrong")]
    WrongPassword,
    /// They would not get into the vault.
    #[error("the saved passwords cannot be read")]
    SecretsUnreadable,
    #[error("not enough memory for the key")]
    NoMemory,
    /// Nothing was changed. These files would stay readable, and nobody agreed to delete
    /// them.
    #[error("some files would stay readable: {}", .0.join(", "))]
    FilesLeft(Vec<String>),
    #[error(transparent)]
    Store(#[from] StoreError),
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

//! Why a folder with a vault does not open.

use std::io;

use super::MasterError;
use crate::files::DataFile;
use crate::store::{OpenError, StoreError};

/// `vault.mrx` is damaged or missing. The open files are no way out: they can be old.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VaultDamage {
    /// Whether `use_previous_copy` has something to use.
    pub previous_copy: bool,
}

/// Nothing was changed.
#[derive(Debug, thiserror::Error)]
pub enum UnlockFailure {
    #[error("the master password is wrong")]
    WrongPassword,
    #[error("not enough memory for the key")]
    NoMemory,
    /// From now on `damage` says the same.
    #[error("vault.mrx is damaged")]
    Damaged(VaultDamage),
    #[error("vault.mrx is from a newer version of the program (format {version})")]
    Newer { version: u32 },
    /// The password is right, but there are also open files, and not only those that the
    /// vault was made from: they can be newer. All open files with data are named.
    #[error("there are also open files: {}", files.join(", "))]
    Conflict { files: Vec<String> },
    /// Trying again can help.
    #[error("{} cannot be used: {_1}", _0.name())]
    Io(DataFile, #[source] io::Error),
}

impl From<OpenError> for UnlockFailure {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::Newer {
                file: DataFile::Vault,
                version,
            } => Self::Newer { version },
            OpenError::Newer { file, .. } => Self::Io(file, io::Error::other(error)),
            OpenError::Io(file, error) => Self::Io(file, error),
            error => Self::Io(DataFile::Vault, io::Error::other(error)),
        }
    }
}

impl From<MasterError> for UnlockFailure {
    fn from(error: MasterError) -> Self {
        match error {
            MasterError::WrongPassword => Self::WrongPassword,
            MasterError::NoMemory => Self::NoMemory,
            MasterError::Store(StoreError::Io(file, error)) => Self::Io(file, error),
            error => Self::Io(DataFile::Vault, io::Error::other(error)),
        }
    }
}

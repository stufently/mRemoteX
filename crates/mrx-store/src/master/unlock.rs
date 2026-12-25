//! The folder before the password. Nothing next to the vault is read or changed until the
//! password is right.

use std::collections::BTreeMap;
use std::io;

use mrx_core::Document;
use secrecy::SecretString;

use super::vault::{Vault, VaultError};
use crate::error::FileError;
use crate::files::DataFile;
use crate::leftovers::OpenFiles;
use crate::store::{
    Folder, Loaded, LockedStore, OpenError, Opened, Problem, Recovery, SecretsKey, Seen, Store,
    Warning, clean_up, load_vault, missing_secrets, open_locked, vault_has_copy,
};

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
            OpenError::Newer { version, .. } => Self::Newer { version },
            OpenError::Io(file, error) => Self::Io(file, error),
            error => Self::Io(DataFile::Vault, io::Error::other(error)),
        }
    }
}

type Unlocked = (Box<Store>, Document, Vec<Warning>);

#[expect(clippy::boxed_local, reason = "`Opened` has it in a box")]
impl LockedStore {
    pub(crate) fn new(folder: Folder, warnings: Vec<Warning>) -> Self {
        Self {
            folder,
            warnings,
            problem: None,
        }
    }

    /// `seen`: the sums from before the problem was found.
    pub(crate) fn damaged(
        folder: Folder,
        warnings: Vec<Warning>,
        problem: Problem,
        seen: [Seen; 3],
    ) -> Self {
        Self {
            folder,
            warnings,
            problem: Some((problem, seen)),
        }
    }

    /// Some: `vault.mrx` is damaged or missing, and no password helps.
    pub fn damage(&self) -> Option<VaultDamage> {
        let (problem, _) = self.problem.as_ref()?;
        Some(damage_of(*problem))
    }

    /// Puts the previous copy in the place of the vault, which stays as
    /// `vault.mrx.damaged-<time>`. If the files have changed since the damage was found, this
    /// changes nothing by itself and looks at the folder again. The result is always `Locked`.
    pub fn use_previous_copy(self: Box<Self>) -> Result<Opened, OpenError> {
        let Self {
            folder,
            warnings,
            problem,
        } = *self;
        match problem {
            Some((problem, seen)) => {
                Box::new(Recovery::new(folder, problem, seen, warnings)).use_previous_copy()
            }
            None => open_locked(folder, warnings),
        }
    }

    pub fn unlock(
        mut self: Box<Self>,
        password: &SecretString,
    ) -> Result<Unlocked, (Box<Self>, UnlockFailure)> {
        let (vault, document, bytes) = match self.open_vault(password) {
            Ok(opened) => opened,
            Err(failure) => return Err((self, failure)),
        };
        let Self {
            folder,
            mut warnings,
            ..
        } = *self;
        warnings.extend(missing_secrets(&document));
        let store = Store {
            folder,
            written: document.clone(),
            files: [(DataFile::Vault, bytes)].into(),
            attempts: BTreeMap::new(),
            secrets_key: SecretsKey::None,
            vault: Some(vault),
            restart_needed: false,
        };
        Ok((Box::new(store), document, warnings))
    }

    /// Reads the vault again: it can have changed while the window waited for the password.
    fn open_vault(
        &mut self,
        password: &SecretString,
    ) -> Result<(Vault, Document, Vec<u8>), UnlockFailure> {
        loop {
            self.problem = None;
            let disk = self.folder.disk.as_ref();
            let seen = Seen::all(disk, DataFile::Vault);
            let damaged = |previous_copy| Problem::Damaged {
                file: DataFile::Vault,
                previous_copy,
            };
            let bytes = match load_vault(disk)? {
                Loaded::Good((), bytes) => bytes,
                Loaded::Bad(problem) => return Err(self.is_damaged(problem, seen)),
                Loaded::Absent => return Err(self.is_damaged(damaged(false), seen)),
            };
            let (vault, document) = match Vault::open(&bytes, password) {
                Ok(opened) => opened,
                Err(VaultError::WrongPassword) => return Err(UnlockFailure::WrongPassword),
                Err(VaultError::NoMemory) => return Err(UnlockFailure::NoMemory),
                Err(VaultError::File(FileError::Newer { version })) => {
                    return Err(UnlockFailure::Newer { version });
                }
                Err(VaultError::File(FileError::Damaged(_))) => {
                    let problem = damaged(vault_has_copy(disk)?);
                    return Err(self.is_damaged(problem, seen));
                }
            };

            let open =
                OpenFiles::find(disk).map_err(|(file, error)| UnlockFailure::Io(file, error))?;
            if !open.match_list(&vault.open_files) {
                let files = open.data();
                return Err(UnlockFailure::Conflict { files });
            }
            clean_up(&mut self.folder, DataFile::Vault, &mut self.warnings)?;
            // The key took a while. The open files go only if this very vault is there.
            let disk = self.folder.disk.as_mut();
            let now = disk.read(DataFile::Vault.name());
            if now.map_err(|error| UnlockFailure::Io(DataFile::Vault, error))?
                == Some(bytes.clone())
            {
                open.erase(disk, &mut self.warnings);
                return Ok((vault, document, bytes));
            }
        }
    }

    fn is_damaged(&mut self, problem: Problem, seen: [Seen; 3]) -> UnlockFailure {
        self.problem = Some((problem, seen));
        UnlockFailure::Damaged(damage_of(problem))
    }
}

fn damage_of(problem: Problem) -> VaultDamage {
    let previous_copy = match problem {
        Problem::Damaged { previous_copy, .. } => previous_copy,
        Problem::Missing { .. } => true,
    };
    VaultDamage { previous_copy }
}

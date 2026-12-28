//! The folder before the password. Nothing next to the vault is read as data or changed until
//! the password is right.

use std::collections::BTreeMap;

use mrx_core::Document;
use secrecy::SecretString;

use super::copy::{has_other_copy, renew_copy};
use super::resolve::Asked;
use super::steps::finish_turning_off;
use super::vault::{Vault, VaultError};
use super::{UnlockFailure, VaultDamage};
use crate::error::FileError;
use crate::files::DataFile;
use crate::leftovers::OpenFiles;
use crate::store::{
    Folder, Loaded, LockedStore, OpenError, Opened, Problem, Recovery, SecretsKey, Seen, Store,
    Warning, clean_up, load_vault, missing_secrets, open_locked, vault_has_copy,
};

type Unlocked = (Box<Store>, Document, Vec<Warning>);

/// A vault that the password has opened.
pub(super) struct Verified {
    pub(super) vault: Vault,
    pub(super) document: Document,
    pub(super) bytes: Vec<u8>,
    /// For the copy, if it is from before an update. See `older_vault`.
    pub(super) older: Option<u32>,
}

impl Verified {
    pub(super) fn into_store(self, folder: Folder) -> Store {
        Store {
            folder,
            written: self.document,
            files: [(DataFile::Vault, self.bytes)].into(),
            attempts: BTreeMap::new(),
            secrets_key: SecretsKey::None,
            vault: Some(self.vault),
            older: self
                .older
                .map(|version| (DataFile::Vault, version))
                .into_iter()
                .collect(),
            restart_needed: false,
        }
    }
}

impl LockedStore {
    /// `problem`: with the sums from before it was found.
    pub(crate) fn new(
        folder: Folder,
        warnings: Vec<Warning>,
        problem: Option<(Problem, [Seen; 3])>,
    ) -> Self {
        Self {
            folder,
            warnings,
            problem,
            asked: None,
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
            ..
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
        let opened = match self.open_vault(password) {
            Ok(opened) => opened,
            Err(failure) => return Err((self, failure)),
        };
        let Self {
            folder,
            mut warnings,
            ..
        } = *self;
        warnings.extend(missing_secrets(&opened.document));
        let document = opened.document.clone();
        Ok((Box::new(opened.into_store(folder)), document, warnings))
    }

    fn open_vault(&mut self, password: &SecretString) -> Result<Verified, UnlockFailure> {
        loop {
            let opened = self.verify(password)?;
            let Verified { vault, bytes, .. } = &opened;
            let disk = self.folder.disk.as_mut();
            let io = |(file, error)| UnlockFailure::Io(file, error);
            let failed = |error| UnlockFailure::Io(DataFile::Vault, error);
            let open = OpenFiles::find(disk).map_err(io)?;
            if !open.match_list(&vault.open_files) {
                let finished = finish_turning_off(disk, &opened, &open).map_err(failed)?;
                // The key took a while: the question is only about this very vault.
                let now = disk.read(DataFile::Vault.name()).map_err(failed)?;
                if finished || now.as_ref() != Some(bytes) {
                    continue;
                }
                let files = open.data();
                self.asked = Some(Asked::new(disk, open));
                return Err(UnlockFailure::Conflict { files });
            }
            clean_up(&mut self.folder, DataFile::Vault, &mut self.warnings)?;
            // The key took a while. The open files go only if this very vault is there.
            let disk = self.folder.disk.as_mut();
            let other_copy = has_other_copy(disk, bytes);
            let now = disk.read(DataFile::Vault.name()).map_err(failed)?;
            if now.as_ref() == Some(bytes) {
                open.erase(disk, &mut self.warnings);
                if other_copy {
                    renew_copy(disk, bytes, &mut self.warnings);
                }
                return Ok(opened);
            }
        }
    }

    /// Reads the vault again: it can have changed while the window waited for the password.
    pub(super) fn verify(&mut self, password: &SecretString) -> Result<Verified, UnlockFailure> {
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
        match Vault::open(&bytes, password) {
            Ok((vault, document, older)) => Ok(Verified {
                vault,
                document,
                bytes,
                older,
            }),
            Err(VaultError::WrongPassword) => Err(UnlockFailure::WrongPassword),
            Err(VaultError::NoMemory) => Err(UnlockFailure::NoMemory),
            Err(VaultError::File(FileError::Newer { version })) => {
                let file = DataFile::Vault;
                Err(UnlockFailure::Newer { file, version })
            }
            Err(VaultError::File(FileError::Damaged(_))) => {
                let problem = damaged(vault_has_copy(disk)?);
                Err(self.is_damaged(problem, seen))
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

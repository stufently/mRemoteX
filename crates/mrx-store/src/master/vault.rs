//! The encrypted file with everything, and saving to it.

use mrx_core::Document;
use secrecy::SecretString;

use crate::container::{
    Content, DataKey, Kdf, KeySlot, SealError, UnlockError, seal, unwrap_with_password,
    wrap_with_password,
};
use crate::error::FileError;
use crate::files::{DataFile, Sums, older_connections, vault_from_json, vault_to_json};
use crate::leftovers::any_left;
use crate::store::{Part, Store, StoreError, Value, Warning, read_vault, seal_failed, used};

/// How to write `vault.mrx` again without the password.
pub(crate) struct Vault {
    slot: KeySlot,
    key: DataKey,
    /// The open files that it replaces, as long as one of them is there.
    pub(crate) open_files: Sums,
}

pub(super) enum VaultError {
    WrongPassword,
    NoMemory,
    File(FileError),
}

impl From<FileError> for VaultError {
    fn from(error: FileError) -> Self {
        Self::File(error)
    }
}

impl Vault {
    pub(super) fn new(
        password: &SecretString,
        kdf: Kdf,
        open_files: Sums,
    ) -> Result<Self, SealError> {
        let key = DataKey::random()?;
        let slot = wrap_with_password(&key, password, kdf)?;
        Ok(Self {
            slot,
            key,
            open_files,
        })
    }

    /// The number is the version of the connections, if it is not the newest one.
    pub(super) fn open(
        bytes: &[u8],
        password: &SecretString,
    ) -> Result<(Self, Document, Option<u32>), VaultError> {
        let sealed = read_vault(bytes)?;
        let slot = sealed.slot().clone();
        let key = unwrap_with_password(&slot, password).map_err(|error| match error {
            UnlockError::WrongPassword => VaultError::WrongPassword,
            UnlockError::NoMemory => VaultError::NoMemory,
        })?;
        let json = sealed.open(&key)?;
        let (document, open_files) = vault_from_json(&json)?;
        let vault = Self {
            slot,
            key,
            open_files,
        };
        Ok((vault, document, older_connections(&json)))
    }

    /// Whether this is the password of the vault.
    pub(super) fn check(&self, password: &SecretString) -> Result<(), UnlockError> {
        unwrap_with_password(&self.slot, password).map(|_| ())
    }

    /// Opens another version of the same vault without the password. None: it is not one.
    pub(super) fn open_same(&self, bytes: &[u8]) -> Option<(Document, Sums)> {
        let sealed = read_vault(bytes).ok()?;
        if *sealed.slot() != self.slot {
            return None;
        }
        vault_from_json(&sealed.open(&self.key).ok()?).ok()
    }

    pub(super) fn seal(&self, document: &Document) -> Result<Vec<u8>, StoreError> {
        self.seal_with(document, &self.open_files)
    }

    pub(super) fn seal_with(
        &self,
        document: &Document,
        list: &Sums,
    ) -> Result<Vec<u8>, StoreError> {
        let file = DataFile::Vault;
        let json = vault_to_json(document, list);
        let json = json.map_err(|error| StoreError::Io(file, error))?;
        seal(Content::Vault, &self.slot, &self.key, &json).map_err(|error| seal_failed(file, error))
    }
}

impl Store {
    /// The other parts stay as they were written last.
    pub(crate) fn save_to_vault(&mut self, part: Part) -> Result<Vec<Warning>, StoreError> {
        let mut document = self.written.clone();
        match part {
            Part::Connections { tree, secrets } => {
                document.secrets = used(&tree, &secrets);
                document.tree = tree;
            }
            Part::KnownHosts(records) => document.known_hosts = records,
            Part::Session(session) => document.session = session,
        }
        let Some(vault) = &mut self.vault else {
            return Err(StoreError::RestartNeeded);
        };
        if !any_left(self.folder.disk.as_ref(), &vault.open_files) {
            vault.open_files.clear();
        }
        let bytes = vault.seal(&document)?;
        let mut warnings = Vec::new();
        let value = Value::All(Box::new(document));
        self.write(DataFile::Vault, bytes, value, &mut warnings)?;
        Ok(warnings)
    }
}

//! The switch from open files to a vault. The order of the steps is what keeps the data.

use std::io;

use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};

use super::vault::Vault;
use super::{MIN_CHARACTERS, MasterError, failed};
use crate::container::Kdf;
use crate::files::{DataFile, Sums};
use crate::leftovers::{OpenFiles, extra_files, late_vaults, split, vault_remains};
use crate::store::{SecretsKey, Store, StoreError, Warning, used};

impl Store {
    /// Encrypts what was saved last. Save the tree and the tabs before.
    ///
    /// `delete`: the files of `ExtraFiles::readable` and `ExtraFiles::older_version` that a
    /// person agreed to delete. If there are others: `FilesLeft`. After any error the master
    /// password is off. If it is `RestartNeeded`, the next start can find it turned on.
    /// `Warning::OldPasswordLeft` names such old vaults that came meanwhile.
    pub fn set_master_password(
        &mut self,
        new: &SecretString,
        delete: &[String],
    ) -> Result<Vec<Warning>, MasterError> {
        self.set_master_password_with(new, delete, Kdf::DEFAULT)
    }

    /// With other numbers for the key. For tests, which would take too long otherwise.
    pub fn set_master_password_with(
        &mut self,
        new: &SecretString,
        delete: &[String],
        kdf: Kdf,
    ) -> Result<Vec<Warning>, MasterError> {
        if self.has_master_password() {
            let text = "there is a master password already";
            return Err(failed(io::Error::new(io::ErrorKind::InvalidInput, text)));
        }
        if new.expose_secret().chars().count() < MIN_CHARACTERS {
            return Err(MasterError::TooShort);
        }
        if matches!(self.secrets_key, SecretsKey::Unreadable) {
            return Err(MasterError::SecretsUnreadable);
        }
        for file in [
            DataFile::Vault,
            DataFile::Secrets,
            DataFile::Connections,
            DataFile::KnownHosts,
            DataFile::Session,
        ] {
            self.check(file)?;
        }
        let extra = extra_files(self.folder.disk.as_ref()).map_err(failed)?;
        let (agreed, others): (Vec<_>, Vec<_>) = extra
            .readable
            .into_iter()
            .chain(extra.older_version)
            .partition(|name| delete.contains(name));
        if !others.is_empty() {
            return Err(MasterError::FilesLeft(others));
        }

        let mut document = self.written.clone();
        document.secrets = used(&document.tree, &document.secrets);
        let vault = Vault::new(new, kdf, self.open_files()?)?;
        let bytes = vault.seal(&document)?;

        // Nothing was written until here.
        let mut warnings = Vec::new();
        let mut former = vault_remains(self.folder.disk.as_ref()).map_err(failed)?;
        former.extend(agreed);
        self.erase_extra(former, &mut warnings)?;
        self.write_vault(&bytes, new, |read, sums| {
            *read == document && *sums == vault.open_files
        })?;
        self.put_vault_in_place(&bytes, &mut warnings)?;

        self.erase_open_files(&vault.open_files, &mut warnings);
        // The key took a while. The question was not about vaults that were put aside, so only
        // copies from before an upgrade are named.
        warnings.extend(late_vaults(self.folder.disk.as_ref(), &[]));
        self.files = [(DataFile::Vault, bytes)].into();
        self.attempts.clear();
        self.secrets_key = SecretsKey::None;
        self.written = document;
        self.vault = Some(vault);
        Ok(warnings)
    }

    /// What the vault replaces, with sums.
    fn open_files(&self) -> Result<Sums, StoreError> {
        let io = |(file, error)| StoreError::Io(file, error);
        let found = OpenFiles::find(self.folder.disk.as_ref()).map_err(io)?;
        // It came after the start, and nobody has read what is in it.
        if let Some(&file) = self.foreign_copies(&found).first() {
            return Err(StoreError::ChangedOutside(file));
        }
        let mut sums = found.sums().map_err(io)?;
        // A first save whose rename has failed. What is in it was not saved, so it is not in
        // the vault either.
        if let Some(name) = sums.keys().find(|name| name.ends_with(".new")) {
            let file = split(name).map_or(DataFile::Connections, |(file, _)| file);
            let error = io::Error::other("the last save is not finished");
            return Err(StoreError::Io(file, error));
        }
        // The vault is made from these bytes, whatever is on the disk by now.
        for (file, bytes) in &self.files {
            sums.insert(file.name().to_owned(), Sha256::digest(bytes).into());
        }
        Ok(sums)
    }
}

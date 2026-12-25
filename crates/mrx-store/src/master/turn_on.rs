//! The switch from open files to a vault. The order of the steps is what keeps the data.

use std::io;

use mrx_core::Document;
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};

use super::vault::{Vault, VaultError};
use super::{MIN_CHARACTERS, MasterError, failed};
use crate::container::Kdf;
use crate::disk::{Erased, copy_name, new_name};
use crate::files::{DataFile, Sums};
use crate::leftovers::{OpenFiles, extra_files, split};
use crate::store::{SecretsKey, Store, StoreError, Warning, exists, used};

impl Store {
    /// Encrypts what was saved last. Save the tree and the tabs before.
    ///
    /// `delete`: the files of `ExtraFiles::readable` that a person agreed to delete. If
    /// there are others: `FilesLeft`. After any error the master password is off. If it
    /// is `RestartNeeded`, the next start can find it turned on.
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
        self.erase_extra(agreed, &mut warnings)?;
        self.write_vault(&bytes, new, |read, sums| {
            *read == document && *sums == vault.open_files
        })?;
        self.put_vault_in_place(&bytes)?;

        let disk = self.folder.disk.as_mut();
        match OpenFiles::find(disk) {
            Ok(open) if open.match_list(&vault.open_files) => open.erase(disk, &mut warnings),
            // One has just changed. The next start asks what to do.
            Ok(open) => warnings.extend(open.data().into_iter().map(Warning::OpenFileLeft)),
            Err((file, _)) => warnings.push(Warning::OpenFileLeft(file.name().to_owned())),
        }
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

    /// Before the vault: after it nothing would look for these files any more.
    fn erase_extra(
        &mut self,
        names: Vec<String>,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), StoreError> {
        for name in names {
            match self.folder.disk.erase(&name) {
                Ok(Erased::Data) => {}
                Ok(Erased::LinkOnly) => warnings.push(Warning::LinkRemoved(name)),
                Err(error) => {
                    let file = split(&name).map_or(DataFile::Connections, |(file, _)| file);
                    return Err(StoreError::Io(file, error));
                }
            }
        }
        Ok(())
    }

    /// Writes `vault.mrx.new` and opens it with the password.
    fn write_vault(
        &mut self,
        bytes: &[u8],
        password: &SecretString,
        is_right: impl Fn(&Document, &Sums) -> bool,
    ) -> Result<(), MasterError> {
        let (disk, name) = (self.folder.disk.as_mut(), DataFile::Vault.name());
        let written = disk.write_new(name, bytes);
        let error = match written.and_then(|()| disk.read(&new_name(name))) {
            Ok(read) => match Vault::open(&read.unwrap_or_default(), password) {
                Ok((vault, document)) if is_right(&document, &vault.open_files) => return Ok(()),
                Err(VaultError::NoMemory) => MasterError::NoMemory,
                _ => failed(io::Error::other("it cannot be read back")),
            },
            Err(error) => failed(error),
        };
        Err(self.give_up(error))
    }

    fn put_vault_in_place(&mut self, bytes: &[u8]) -> Result<(), MasterError> {
        // The key took a while, and a synchronization can have brought another vault.
        for theirs in [
            DataFile::Vault.name().to_owned(),
            copy_name(DataFile::Vault.name()),
        ] {
            match exists(self.folder.disk.as_ref(), &theirs) {
                Ok(false) => {}
                Ok(true) => {
                    let changed = StoreError::ChangedOutside(DataFile::Vault);
                    return Err(self.give_up(changed.into()));
                }
                Err(error) => return Err(self.give_up(failed(error))),
            }
        }
        let (disk, name) = (self.folder.disk.as_mut(), DataFile::Vault.name());
        let renamed = disk.rename(&new_name(name), name);
        // No error: the content is on the disk, and the next start finds it under either name.
        let _ = disk.sync_dir();
        // An error can come after the rename, too. These bytes were opened a moment ago.
        match disk.read(name) {
            Ok(Some(now)) if now == bytes => Ok(()),
            Ok(None) => {
                let gone = || io::ErrorKind::NotFound.into();
                Err(self.give_up(failed(renamed.err().unwrap_or_else(gone))))
            }
            Ok(Some(_)) | Err(_) => {
                self.restart_needed = true;
                Err(StoreError::RestartNeeded.into())
            }
        }
    }

    /// The next start would take a whole `vault.mrx.new` for the vault, and all that was
    /// saved since would be hidden. So it goes, or nothing is saved any more.
    fn give_up(&mut self, error: MasterError) -> MasterError {
        match self.folder.disk.erase(&new_name(DataFile::Vault.name())) {
            Ok(_) => error,
            Err(_) => {
                self.restart_needed = true;
                StoreError::RestartNeeded.into()
            }
        }
    }
}

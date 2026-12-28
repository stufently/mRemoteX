//! Keeping the vault: what is in the open files next to it stays under other names.

use std::io;

use secrecy::SecretString;
use sha2::{Digest, Sha256};

use super::copy::{has_other_copy, renew_copy};
use super::{MasterError, UnlockFailure, failed, no_master_password};
use crate::disk::new_name;
use crate::files::{DataFile, Sums};
use crate::leftovers::{OpenFiles, split};
use crate::store::{Store, StoreError, Warning, clean_up, free_name, set_aside};

impl Store {
    /// The open files are copied first. Then the vault gets their list, and from this one
    /// rename on they are leftovers. A stop never leaves a part of them as a new question.
    pub(super) fn put_open_files_aside(
        &mut self,
        password: &SecretString,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), UnlockFailure> {
        clean_up(&mut self.folder, DataFile::Vault, warnings)?;
        let mut copies = Vec::new();
        let result = self
            .copy_open_files(&mut copies)
            .and_then(|list| self.adopt(list, password, warnings));
        if let Err(error) = result {
            // The files themselves are still there. But if nobody knows whether the vault
            // has their list, the next unlock can erase them, and then the copies count.
            if !self.restart_needed {
                for copy in copies {
                    let _ = self.folder.disk.erase(&new_name(&copy));
                    let _ = self.folder.disk.erase(&copy);
                }
            }
            return Err(error.into());
        }
        let list = self.vault.as_ref().map(|vault| vault.open_files.clone());
        self.erase_open_files(&list.unwrap_or_default(), warnings);
        let disk = self.folder.disk.as_mut();
        if let Some(vault) = self.files.get(&DataFile::Vault)
            && has_other_copy(disk, vault)
        {
            renew_copy(disk, vault, warnings);
        }
        Ok(())
    }

    /// The sums of what was copied.
    fn copy_open_files(&mut self, copies: &mut Vec<String>) -> Result<Sums, MasterError> {
        let disk = self.folder.disk.as_mut();
        let open = OpenFiles::find(disk).map_err(|(file, error)| StoreError::Io(file, error))?;
        let file_of = |name: &str| split(name).map_or(DataFile::Connections, |(file, _)| file);
        // Too long to be copied, and also too long to be a file of this program.
        for (name, _) in open
            .contents()
            .iter()
            .filter(|(_, content)| content.too_long)
        {
            let file = file_of(name);
            let moved = set_aside(disk, name, file, "outside");
            moved.map_err(|error| StoreError::Io(file, error))?;
        }
        let mut list = Sums::new();
        for (name, _) in open
            .contents()
            .iter()
            .filter(|(_, content)| !content.too_long)
        {
            let file = file_of(name);
            let failed = |error| StoreError::Io(file, error);
            let Some(bytes) = disk.read(name).map_err(failed)? else {
                continue;
            };
            let copy = free_name(disk, file.name(), "outside").map_err(failed)?;
            copies.push(copy.clone());
            disk.write_new(&copy, &bytes).map_err(failed)?;
            disk.rename(&new_name(&copy), &copy).map_err(failed)?;
            if disk.read(&copy).map_err(failed)?.as_ref() != Some(&bytes) {
                return Err(failed(io::Error::other("the copy cannot be read back")).into());
            }
            list.insert(name.clone(), Sha256::digest(&bytes).into());
        }
        // The files themselves go next, so this must have worked.
        disk.sync_dir().map_err(failed)?;
        Ok(list)
    }

    fn adopt(
        &mut self,
        list: Sums,
        password: &SecretString,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), MasterError> {
        let vault = self.vault.as_ref().ok_or_else(no_master_password)?;
        let document = self.written.clone();
        let bytes = vault.seal_with(&document, &list)?;
        self.keep_old_files()?;
        self.write_vault(&bytes, password, |read, sums| {
            *read == document && *sums == list
        })?;
        self.put_vault_in_place(&bytes, warnings)?;
        self.files.insert(DataFile::Vault, bytes);
        if let Some(vault) = &mut self.vault {
            vault.open_files = list;
        }
        Ok(())
    }
}

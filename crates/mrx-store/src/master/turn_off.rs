//! The switch from the vault back to open files.
//!
//! The vault gets the sums of the open files before the first of them is written. So a stop
//! in the middle leaves files that the next unlock knows as ours. When all of them are there
//! and can be read, the vault goes, its copies first: the previous one alone would count as a vault.

use std::collections::BTreeMap;
use std::io;

use mrx_core::Document;
use secrecy::SecretString;
use sha2::{Digest, Sha256};

use super::{MasterError, failed, no_master_password};
use crate::container::{Content, seal};
use crate::disk::{Erased, copy_name, new_name, replace};
use crate::files::{
    DataFile, Sums, connections_to_json, known_hosts_to_json, old_versions, secrets_to_json,
    session_to_json, unfinished_versions,
};
use crate::leftovers::{OpenFiles, has_content, split};
use crate::store::{
    Read, SecretsKey, Store, StoreError, Warning, new_key, read_files, ready, seal_failed,
};

impl Store {
    /// Writes what was saved last to open files. After any error the master password is on.
    /// If it is `RestartNeeded`, the next start can find it turned off.
    pub fn remove_master_password(
        &mut self,
        old: &SecretString,
    ) -> Result<Vec<Warning>, MasterError> {
        self.check(DataFile::Vault)?;
        let vault = self.vault.as_ref().ok_or_else(no_master_password)?;
        vault.check(old)?;
        let document = self.written.clone();
        let files = self.as_open_files(&document)?;
        let sum = |(file, bytes): &(DataFile, Vec<u8>)| {
            (file.name().to_owned(), Sha256::digest(bytes).into())
        };
        let list: Sums = files.iter().map(sum).collect();
        let bytes = vault.seal_with(&document, &list)?;

        // Nothing was written until here.
        let mut warnings = Vec::new();
        // The key took a while, and only our vault has what is in the leftovers.
        self.check(DataFile::Vault)?;
        self.erase_own_open_files()?;
        // After an error the master password is on, and the vault is a new one.
        self.keep_old_file()?;
        self.write_vault(&bytes, old, |read, sums| *read == document && *sums == list)?;
        self.put_vault_in_place(&bytes, &mut warnings)?;
        self.files.insert(DataFile::Vault, bytes);
        if let Some(vault) = &mut self.vault {
            vault.open_files = list;
        }
        match self.leave_vault(files, &document, &mut warnings) {
            Ok(read) => {
                self.files = read.files;
                self.secrets_key = read.secrets_key;
                self.vault = None;
                Ok(warnings)
            }
            Err(error) => {
                self.take_back();
                Err(error)
            }
        }
    }

    /// In the order in which they are written: the passwords before the tree.
    fn as_open_files(&self, document: &Document) -> Result<Vec<(DataFile, Vec<u8>)>, StoreError> {
        let mut files = Vec::new();
        if document.secrets.iter().next().is_some() {
            let file = DataFile::Secrets;
            let json = secrets_to_json(&document.secrets);
            let json = json.map_err(|error| StoreError::Io(file, error))?;
            let SecretsKey::Open(slot, key) = new_key(&self.folder)? else {
                return Err(StoreError::SecretsUnreadable);
            };
            let sealed = seal(Content::Secrets, &slot, &key, &json);
            files.push((file, sealed.map_err(|error| seal_failed(file, error))?));
        }
        for (file, json) in [
            (
                DataFile::KnownHosts,
                known_hosts_to_json(&document.known_hosts),
            ),
            (DataFile::Session, session_to_json(&document.session)),
            (DataFile::Connections, connections_to_json(&document.tree)),
        ] {
            files.push((file, ready(file, json)?));
        }
        Ok(files)
    }

    /// What is next to the vault would be written over. Leftovers of this program go, and
    /// anything else is somebody else's: the next start asks about it.
    fn erase_own_open_files(&mut self) -> Result<(), MasterError> {
        let io = |(file, error)| StoreError::Io(file, error);
        let list = self.vault.as_ref().map(|vault| &vault.open_files);
        let disk = self.folder.disk.as_mut();
        let open = OpenFiles::find(disk).map_err(io)?;
        if !list.is_some_and(|list| open.match_list(list)) {
            let name = open.data().into_iter().next();
            let file = name.and_then(|name| Some(split(&name)?.0));
            return Err(StoreError::ChangedOutside(file.unwrap_or(DataFile::Connections)).into());
        }
        let names: Vec<_> = open
            .names()
            .map(|(file, name)| (file, name.to_owned()))
            .collect();
        if names.is_empty() {
            return Ok(());
        }
        open.erase(disk, &mut Vec::new());
        match names.into_iter().find(|(_, name)| has_content(disk, name)) {
            None => Ok(()),
            Some((file, _)) => {
                let error = io::Error::other("an old file cannot be deleted");
                Err(StoreError::Io(file, error).into())
            }
        }
    }

    fn leave_vault(
        &mut self,
        files: Vec<(DataFile, Vec<u8>)>,
        document: &Document,
        warnings: &mut Vec<Warning>,
    ) -> Result<Read, MasterError> {
        // The key took a while: again, right before the first write.
        self.erase_own_open_files()?;
        for (file, bytes) in &files {
            let written = replace(self.folder.disk.as_mut(), *file, bytes);
            written.map_err(|error| StoreError::Io(*file, error))?;
        }
        // As the next start will do it, with the key from the system.
        let unreadable = || failed(io::Error::other("the open files cannot be read back"));
        let files: BTreeMap<_, _> = files.into_iter().collect();
        let read = match read_files(&self.folder) {
            Ok(Ok(read)) if read.written == *document && read.files == files => read,
            _ => return Err(unreadable()),
        };

        self.check(DataFile::Vault)?;
        let vault = DataFile::Vault;
        let (disk, name) = (self.folder.disk.as_mut(), vault.name());
        let copy = copy_name(name);
        let mut others = vec![new_name(name), new_name(&copy), copy];
        // Under the next master password they would open with this one.
        others.extend(unfinished_versions(disk, vault).map_err(failed)?);
        others.extend(old_versions(disk, vault).map_err(failed)?);
        for name in others {
            // Empty for this program can be full after a power loss, so only a success counts.
            match disk.erase(&name).or_else(|_| disk.erase(&name)) {
                Ok(Erased::Data) => {}
                Ok(Erased::LinkOnly) => warnings.push(Warning::LinkRemoved(name)),
                Err(error) => return Err(failed(error)),
            }
        }
        let erased = disk.erase(name);
        let _ = disk.sync_dir();
        // An error can come after the file was emptied, and then it is gone.
        match disk.read(name) {
            Ok(None) => Ok(read),
            Ok(Some(_)) => {
                let back = || io::ErrorKind::AlreadyExists.into();
                Err(failed(erased.err().unwrap_or_else(back)))
            }
            Err(_) => {
                self.restart_needed = true;
                Err(StoreError::RestartNeeded.into())
            }
        }
    }

    /// The open files go again, but only while the vault that has the same is there. What
    /// stays is in its list, and the next unlock erases it.
    fn take_back(&mut self) {
        if self.check(DataFile::Vault).is_ok() {
            let _ = self.erase_own_open_files();
        }
    }
}

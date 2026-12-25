//! Saving one part.

use std::collections::BTreeSet;
use std::io;

use mrx_core::{Secrets, Tree};
use zeroize::Zeroizing;

use super::load::{Loaded, load_vault};
use super::used::{only, saved_secrets};
use super::{Folder, OpenError, Part, SecretsKey, Store, StoreError, Value, Warning};
use crate::container::{Content, DataKey, KeySlot, SealError, seal};
use crate::disk::{MAX_FILE, copy_name, replace};
use crate::files::{
    DataFile, connections_to_json, known_hosts_to_json, secrets_to_json, session_to_json,
};

impl Store {
    /// Writes nothing if one of the files was changed by somebody else, or if one would be
    /// too large. After `Io` it is safe to try again.
    pub fn save(&mut self, part: Part) -> Result<Vec<Warning>, StoreError> {
        self.check(DataFile::Vault)?;
        if self.vault.is_some() {
            return self.save_to_vault(part);
        }
        let mut warnings = Vec::new();
        match part {
            Part::Connections { tree, secrets } => {
                self.check(DataFile::Secrets)?;
                self.check(DataFile::Connections)?;
                let json = ready(DataFile::Connections, connections_to_json(&tree))?;
                // The passwords first, see the top of `store.rs`.
                if let Some((sealed, secrets)) = self.seal_secrets(&tree, &secrets)? {
                    let value = Value::Secrets(secrets);
                    self.write(DataFile::Secrets, sealed, value, &mut warnings)?;
                }
                self.write(
                    DataFile::Connections,
                    json,
                    Value::Tree(tree),
                    &mut warnings,
                )?;
            }
            Part::KnownHosts(records) => {
                self.check(DataFile::KnownHosts)?;
                let json = ready(DataFile::KnownHosts, known_hosts_to_json(&records))?;
                let value = Value::KnownHosts(records);
                self.write(DataFile::KnownHosts, json, value, &mut warnings)?;
            }
            Part::Session(session) => {
                self.check(DataFile::Session)?;
                let json = ready(DataFile::Session, session_to_json(&session))?;
                let value = Value::Session(session);
                self.write(DataFile::Session, json, value, &mut warnings)?;
            }
        }
        Ok(warnings)
    }

    /// Is the file still what was written last?
    pub(crate) fn check(&mut self, file: DataFile) -> Result<(), StoreError> {
        if self.restart_needed {
            return Err(StoreError::RestartNeeded);
        }
        let changed = Err(StoreError::ChangedOutside(file));
        let failed = |error| StoreError::Io(file, error);
        let disk = self.folder.disk.as_mut();
        if file == DataFile::Vault && !self.files.contains_key(&file) {
            // Any sign of it counts, as at the start.
            return match load_vault(disk) {
                Ok(Loaded::Absent) => Ok(()),
                Err(OpenError::Io(_, error)) => Err(failed(error)),
                Ok(_) | Err(_) => changed,
            };
        }
        if self.has_foreign_copy(file)? {
            return changed;
        }
        let disk = self.folder.disk.as_mut();
        let now = match disk.read(file.name()) {
            Err(error) if error.kind() == io::ErrorKind::FileTooLarge => return changed,
            now => now.map_err(failed)?,
        };
        if now.as_ref() == self.files.get(&file) {
            return Ok(());
        }
        let attempt = self.attempts.get(&file).map(|(bytes, _)| bytes);
        if now.is_none() || now.as_ref() != attempt {
            return changed;
        }
        // An error came after the new file was in place. From now on its passwords are the
        // ones to keep, so the name must not go back to the file before.
        disk.sync_dir().map_err(failed)?;
        self.settle(file);
        Ok(())
    }

    /// The new `secrets.mrx` and what is in it. None: it stays as it is.
    fn seal_secrets(
        &mut self,
        tree: &Tree,
        secrets: &Secrets,
    ) -> Result<Option<(Vec<u8>, Secrets)>, StoreError> {
        let ids = |tree| saved_secrets(tree).into_iter().map(|(.., id)| id);
        let mut used: BTreeSet<_> = ids(tree).collect();
        let new = only(secrets, &used);
        if matches!(self.secrets_key, SecretsKey::Unreadable) {
            let nothing_new = new.iter().next().is_none();
            return nothing_new
                .then_some(None)
                .ok_or(StoreError::SecretsUnreadable);
        }
        // Until the new tree is there, the one on the disk needs its passwords, and then
        // the previous copy does.
        used.extend(ids(&self.written.tree));
        let old = only(&self.written.secrets, &used);
        let both = old.iter().chain(new.iter());
        let all: Secrets = both.map(|(id, value)| (id, value.clone())).collect();
        if all == self.written.secrets {
            return Ok(None);
        }

        let file = DataFile::Secrets;
        let failed = |error| seal_failed(file, error);
        let json = secrets_to_json(&all).map_err(|error| StoreError::Io(file, error))?;
        if !matches!(self.secrets_key, SecretsKey::Open(..)) {
            self.secrets_key = new_key(&self.folder)?;
        }
        let SecretsKey::Open(slot, key) = &self.secrets_key else {
            return Err(StoreError::SecretsUnreadable);
        };
        let sealed = seal(Content::Secrets, slot, key, &json).map_err(failed)?;
        Ok(Some((sealed, all)))
    }

    pub(crate) fn write(
        &mut self,
        file: DataFile,
        bytes: Vec<u8>,
        value: Value,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), StoreError> {
        let failed = |error| StoreError::Io(file, error);
        let disk = self.folder.disk.as_mut();
        // A rename puts a file in the place of a link.
        let mut links = Vec::new();
        for name in [file.name().to_owned(), copy_name(file.name())] {
            if disk.is_link(&name).map_err(failed)? {
                links.push(Warning::LinkRemoved(name));
            }
        }
        let written = replace(disk, file, &bytes);
        self.attempts.insert(file, (bytes, value));
        written.map_err(failed)?;
        self.settle(file);
        warnings.append(&mut links);
        Ok(())
    }

    /// What was attempted is on the disk.
    fn settle(&mut self, file: DataFile) {
        let Some((bytes, value)) = self.attempts.remove(&file) else {
            return;
        };
        self.files.insert(file, bytes);
        match value {
            Value::Tree(tree) => self.written.tree = tree,
            Value::Secrets(secrets) => self.written.secrets = secrets,
            Value::KnownHosts(records) => self.written.known_hosts = records,
            Value::Session(session) => self.written.session = session,
            Value::All(document) => self.written = *document,
        }
    }
}

pub(crate) fn seal_failed(file: DataFile, error: SealError) -> StoreError {
    match error {
        SealError::TooLarge => StoreError::TooLarge(file),
        error => StoreError::Io(file, io::Error::other(error)),
    }
}

/// Protected by the system, for a `secrets.mrx` that is not there yet.
pub(crate) fn new_key(folder: &Folder) -> Result<SecretsKey, StoreError> {
    let key = DataKey::random().map_err(|error| seal_failed(DataFile::Secrets, error))?;
    let blob = folder.protector.protect(key.expose());
    let blob = blob.map_err(StoreError::Protect)?;
    Ok(SecretsKey::Open(KeySlot::Dpapi { blob }, key))
}

/// Checked before the first file is written, so that a part is written whole or not at all.
pub(crate) fn ready(
    file: DataFile,
    json: io::Result<Zeroizing<Vec<u8>>>,
) -> Result<Vec<u8>, StoreError> {
    let json = json.map_err(|error| StoreError::Io(file, error))?;
    if json.len() > MAX_FILE {
        return Err(StoreError::TooLarge(file));
    }
    Ok(json.to_vec())
}

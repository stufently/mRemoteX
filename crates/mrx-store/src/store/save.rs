//! Saving one part.

use std::io;

use zeroize::Zeroizing;

use super::load::{Loaded, load_vault};
use super::{OpenError, Part, Store, StoreError, Value, Warning};
use crate::disk::{MAX_FILE, copy_name, replace};
use crate::files::{
    DataFile, connections_to_json, keep_old_version, known_hosts_to_json, session_to_json,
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

    /// Before the first write after an upgrade, whatever it is: a copy of the file that an
    /// older program can read. Turning the master password on or changing it makes none, and
    /// deletes what is there: no other password may open anything.
    pub(crate) fn keep_old_file(&mut self) -> Result<(), StoreError> {
        let file = match self.vault {
            Some(_) => DataFile::Vault,
            None => DataFile::Connections,
        };
        let (Some(version), Some(bytes)) = (self.older, self.files.get(&file)) else {
            return Ok(());
        };
        keep_old_version(self.folder.disk.as_mut(), file, version, bytes)
            .map_err(|error| StoreError::Io(file, error))
    }

    pub(crate) fn write(
        &mut self,
        file: DataFile,
        bytes: Vec<u8>,
        value: Value,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), StoreError> {
        self.keep_old_file()?;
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
        if matches!(value, Value::Tree(_) | Value::All(_)) {
            self.older = None;
        }
        match value {
            Value::Tree(tree) => self.written.tree = tree,
            Value::Secrets(secrets) => self.written.secrets = secrets,
            Value::KnownHosts(records) => self.written.known_hosts = records,
            Value::Session(session) => self.written.session = session,
            Value::All(document) => self.written = *document,
        }
    }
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

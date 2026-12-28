//! Files of somebody else: a change from outside, and passwords of another account.

use std::io;

use mrx_core::Secrets;

use super::aside::{exists, set_aside};
use super::{SecretsKey, Store, StoreError};
use crate::disk::{Disk, copy_name, new_name};
use crate::files::{DataFile, is_old_version, old_versions};
use crate::leftovers::{OpenFiles, split};

impl Store {
    /// After `ChangedOutside`: puts back what this program wrote last. The other version
    /// stays as `<name>.outside-<time>`. Always an error for `KnownHosts`: a key that
    /// somebody has removed from the file must not come back.
    pub fn keep_mine(&mut self, file: DataFile) -> Result<(), StoreError> {
        if file == DataFile::KnownHosts {
            return Err(StoreError::ChangedOutside(file));
        }
        match self.check(file) {
            Err(StoreError::ChangedOutside(_)) => {}
            // It stops no save, but turning the master password on.
            Ok(()) if self.has_foreign_copy(file, |_| true)? => {}
            unchanged => return unchanged,
        }
        self.put_back(file)
            .map_err(|error| StoreError::Io(file, error))
    }

    /// The first save of a file must not begin next to such a copy: a later one would
    /// write over it. Next to a vault the open files are no business of a save.
    /// Nobody hears of a session that is not saved, and no save writes over its old versions, so
    /// those do not count.
    pub(super) fn stops_a_save(&self, file: DataFile) -> Result<bool, StoreError> {
        self.has_foreign_copy(file, |end| {
            file != DataFile::Session || !is_old_version(end)
        })
    }

    /// `counts`: whether one with this end of the name does.
    fn has_foreign_copy(
        &self,
        file: DataFile,
        counts: impl Fn(&str) -> bool,
    ) -> Result<bool, StoreError> {
        if self.vault.is_some() || self.files.contains_key(&file) {
            return Ok(false);
        }
        let found = OpenFiles::find(self.folder.disk.as_ref());
        let found = found.map_err(|(file, error)| StoreError::Io(file, error))?;
        let mut names = found.data();
        names.retain(|name| name.strip_prefix(file.name()).is_some_and(&counts));
        Ok(self.foreign(names).contains(&file))
    }

    /// Files of which this store has nothing, but there is a copy with data. What its own
    /// failed first save has left does not count, under either name.
    pub(crate) fn foreign_copies(&self, found: &OpenFiles) -> Vec<DataFile> {
        self.foreign(found.data())
    }

    fn foreign(&self, names: Vec<String>) -> Vec<DataFile> {
        let disk = self.folder.disk.as_ref();
        let is_own = |name: &str, file: DataFile| {
            let own = self.attempts.get(&file).map(|(own, _)| own);
            (name == file.name() || name == new_name(file.name()))
                && own.is_some()
                && disk.read(name).is_ok_and(|now| now.as_ref() == own)
        };
        let foreign = names.into_iter().filter_map(|name| {
            let (file, _) = split(&name)?;
            (!self.files.contains_key(&file) && !is_own(&name, file)).then_some(file)
        });
        foreign.collect()
    }

    fn put_back(&mut self, file: DataFile) -> io::Result<()> {
        let (name, disk) = (file.name(), self.folder.disk.as_mut());
        if let Some(mine) = self.files.get(&file) {
            let new = new_name(name);
            // Without the file a whole `.new` is the file, as at the start. Writing would
            // destroy it. It is the own one if an error came between the two renames.
            if !exists(disk, name)? && !disk.is_link(&new)? && is_whole(disk, &new, file)? {
                disk.rename(&new, name)?;
            }
            if !matches!(disk.read(name), Ok(Some(now)) if now == *mine) {
                // First, so that the next start finds it if the program stops between the
                // two renames.
                disk.write_new(name, mine)?;
                set_aside(disk, name, file, "outside")?;
                disk.rename(&new, name)?;
            }
        } else {
            // There was no such file. A copy alone would count as a missing file.
            let mut others = vec![copy_name(name), new_name(name)];
            others.extend(old_versions(disk, file)?);
            others.push(name.to_owned());
            for other in others {
                set_aside(disk, &other, file, "outside")?;
            }
        }
        disk.sync_dir()
    }

    /// Only after `Warning::SecretsUnreadable`. The old file and its copy stay as
    /// `secrets.mrx.unreadable-<time>`: the other account can still read them.
    pub fn start_new_secrets(&mut self) -> io::Result<()> {
        if !matches!(self.secrets_key, SecretsKey::Unreadable) {
            let text = "the saved passwords can be read";
            return Err(io::Error::new(io::ErrorKind::InvalidInput, text));
        }
        let file = DataFile::Secrets;
        let disk = self.folder.disk.as_mut();
        // The copy first: alone it would count as a missing file.
        for name in [copy_name(file.name()), file.name().to_owned()] {
            set_aside(disk, &name, file, "unreadable")?;
        }
        self.files.remove(&file);
        self.written.secrets = Secrets::default();
        self.secrets_key = SecretsKey::None;
        // No error: if the names go back, the next start asks again, and nothing is lost.
        let _ = self.folder.disk.sync_dir();
        Ok(())
    }
}

fn is_whole(disk: &dyn Disk, name: &str, file: DataFile) -> io::Result<bool> {
    match disk.read(name) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => Ok(false),
        found => Ok(found?.is_some_and(|bytes| file.is_whole(&bytes))),
    }
}

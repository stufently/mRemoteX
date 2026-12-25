//! Files of somebody else: a change from outside, and passwords of another account.

use std::io;

use mrx_core::Secrets;

use super::aside::set_aside;
use super::{SecretsKey, Store, StoreError};
use crate::disk::{copy_name, new_name};
use crate::files::DataFile;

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
            unchanged => return unchanged,
        }
        self.put_back(file)
            .map_err(|error| StoreError::Io(file, error))
    }

    fn put_back(&mut self, file: DataFile) -> io::Result<()> {
        let (name, disk) = (file.name(), self.folder.disk.as_mut());
        if let Some(mine) = self.files.get(&file) {
            // First, so that the next start finds it if the program stops between the
            // two renames.
            disk.write_new(name, mine)?;
            set_aside(disk, name, file, "outside")?;
            disk.rename(&new_name(name), name)?;
        } else {
            // There was no such file. A copy alone would count as a missing file.
            for other in [copy_name(name), new_name(name), name.to_owned()] {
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

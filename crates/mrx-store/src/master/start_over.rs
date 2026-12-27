//! The way out if nobody knows the password. The vault stays under another name.

use std::io;

use super::MasterError;
use crate::disk::Disk;
use crate::files::DataFile;
use crate::leftovers::{ShownFile, agreed, find_to_erase, to_ask};
use crate::store::{LockedStore, OpenError, Opened, StoreError, load_vault};

impl From<OpenError> for MasterError {
    fn from(error: OpenError) -> Self {
        let (file, error) = match error {
            OpenError::Io(file, error) => (file, error),
            OpenError::Newer { file, .. } => (file, io::Error::other(error)),
            error => (DataFile::Vault, io::Error::other(error)),
        };
        StoreError::Io(file, error).into()
    }
}

impl LockedStore {
    /// The open files with data next to the vault. To show before `start_over`: they can be
    /// newer than the vault. An agreement to delete them counts for what is in them now,
    /// so there is none for a file that cannot be read.
    pub fn open_files(&self) -> io::Result<Vec<ShownFile>> {
        let open = find_to_erase(self.folder.disk.as_ref())?;
        Ok(to_ask(&open, &[]))
    }

    /// Goes on with nothing. The vault and its copies stay as `vault.mrx.locked-<time>`: the
    /// password can come back.
    ///
    /// `delete`: the files of `open_files` that a person agreed to delete. If there are
    /// others, or if one has changed since it was shown or cannot be read: `FilesLeft`.
    /// After any error the folder is locked as before.
    pub fn start_over(
        mut self: Box<Self>,
        delete: &[ShownFile],
    ) -> Result<Opened, (Box<Self>, MasterError)> {
        if let Err(error) = self.erase_agreed(delete) {
            return Err((self, error));
        }
        // Only now: without the vault the next start would open what is still there.
        if let Err(error) = self.put_vault_aside("locked") {
            let error = StoreError::Io(DataFile::Vault, error);
            return Err((self, error.into()));
        }
        self.open_without_vault()
    }

    fn erase_agreed(&mut self, delete: &[ShownFile]) -> Result<(), MasterError> {
        // A vault of a newer program is not ours to move.
        load_vault(self.folder.disk.as_ref())?;
        let failed = |file, error| MasterError::from(StoreError::Io(file, error));
        let find = |disk: &dyn Disk| {
            find_to_erase(disk).map_err(|error| failed(DataFile::Connections, error))
        };
        let open = find(self.folder.disk.as_ref())?;
        agreed(to_ask(&open, delete), delete).map_err(MasterError::FilesLeft)?;
        for found in &open {
            let link = self.folder.disk.is_link(&found.name);
            if link.map_err(|error| failed(found.file, error))? {
                let text = "it is a link, and its content is also somewhere else";
                return Err(failed(found.file, io::Error::other(text)));
            }
        }
        // The first one that stays ends this: if it is a `.new`, it would take the place of the
        // file itself. A file can also be empty and the flush have failed: then a power loss
        // brings the content back, and without the vault the next start would open it.
        let disk = self.folder.disk.as_mut();
        let erased = open.iter().try_for_each(|found| match found.erase(disk) {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(MasterError::FilesLeft(vec![found.name.clone()])),
            Err(_) => Err(failed(found.file, cannot_be_deleted())),
        });
        let _ = disk.sync_dir();
        erased?;

        // Whatever the disk has said: look, also for files that have just come.
        let open = find(self.folder.disk.as_ref())?;
        agreed(to_ask(&open, &[]), &[]).map_err(MasterError::FilesLeft)?;
        match open.iter().find(|found| found.has_content()) {
            None => Ok(()),
            Some(found) => Err(failed(found.file, cannot_be_deleted())),
        }
    }
}

fn cannot_be_deleted() -> io::Error {
    io::Error::other("it cannot be deleted")
}

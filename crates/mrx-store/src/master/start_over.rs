//! The way out if nobody knows the password. The vault stays under another name.

use std::io;

use super::MasterError;
use crate::files::DataFile;
use crate::leftovers::{OpenFiles, ShownFile, agreed, has_content, split};
use crate::store::{LockedStore, OpenError, Opened, StoreError, Warning, load_vault};

type Found = (DataFile, io::Error);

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
    /// newer than the vault. An agreement to delete them counts for what is in them now.
    pub fn open_files(&self) -> io::Result<Vec<ShownFile>> {
        let open = OpenFiles::find(self.folder.disk.as_ref()).map_err(|(_, error)| error)?;
        Ok(open.shown())
    }

    /// Goes on with nothing. The vault and its copies stay as `vault.mrx.locked-<time>`: the
    /// password can come back.
    ///
    /// `delete`: the files of `open_files` that a person agreed to delete. If there are
    /// others, or if one has changed since it was shown: `FilesLeft`.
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
        let failed = |(file, error): Found| StoreError::Io(file, error);
        let open = OpenFiles::find(self.folder.disk.as_ref()).map_err(failed)?;
        agreed(open.shown(), delete).map_err(MasterError::FilesLeft)?;
        for (file, name) in open.names() {
            let link = self.folder.disk.is_link(name);
            if link.map_err(|error| failed((file, error)))? {
                let text = "it is a link, and its content is also somewhere else";
                return Err(failed((file, io::Error::other(text))).into());
            }
        }
        // A file can be empty and the flush have failed: then a power loss brings the content
        // back, and without the vault the next start would open it.
        let mut warnings = Vec::new();
        if let Some(name) = open.erase_unchanged(self.folder.disk.as_mut(), &mut warnings) {
            return Err(MasterError::FilesLeft(vec![name]));
        }
        let not_erased = warnings.into_iter().find_map(|warning| match warning {
            Warning::OpenFileLeft(name) => Some(name),
            _ => None,
        });
        if let Some(name) = not_erased {
            let file = split(&name).map_or(DataFile::Connections, |(file, _)| file);
            return Err(failed((file, io::Error::other("it cannot be deleted"))).into());
        }

        // Whatever the disk has said: look, also for files that have just come.
        let disk = self.folder.disk.as_ref();
        let open = OpenFiles::find(disk).map_err(failed)?;
        agreed(open.shown(), &[]).map_err(MasterError::FilesLeft)?;
        match open.names().find(|(_, name)| has_content(disk, name)) {
            None => Ok(()),
            Some((file, _)) => {
                let error = io::Error::other("it cannot be deleted");
                Err(failed((file, error)).into())
            }
        }
    }
}

//! The answer to open files next to a vault that does not have them.

use std::io;

use secrecy::SecretString;

use super::unlock::Verified;
use super::{Keep, UnlockFailure};
use crate::disk::{Disk, copy_name, new_name};
use crate::files::DataFile;
use crate::leftovers::{Contents, OpenFiles};
use crate::store::{
    LockedStore, OpenError, Opened, Seen, exists, missing_secrets, read_files, reopen, set_aside,
};

type Failed = (Box<LockedStore>, UnlockFailure);

/// The state that a `Conflict` was about.
#[derive(PartialEq, Eq)]
pub(crate) struct Asked {
    vault: [Seen; 3],
    open: Contents,
}

impl Asked {
    pub(super) fn new(disk: &dyn Disk, open: OpenFiles) -> Self {
        Self {
            vault: Seen::all(disk, DataFile::Vault),
            open: open.contents().clone(),
        }
    }
}

impl LockedStore {
    /// The answer to `UnlockFailure::Conflict`. If the folder is not as it was then, this
    /// does the same as `unlock`: the vault opens, or there is a new question.
    ///
    /// With `Keep::OpenFiles` the result can be anything that `open` gives.
    pub fn resolve(
        mut self: Box<Self>,
        password: &SecretString,
        keep: Keep,
    ) -> Result<Opened, Failed> {
        let unlock = |waiting: Box<Self>| {
            let unlocked = waiting.unlock(password);
            unlocked.map(|(store, document, warnings)| Opened::Ready(store, document, warnings))
        };
        if self.asked.is_none() {
            return unlock(self);
        }
        let opened = match self.verify(password) {
            Ok(opened) => opened,
            Err(failure) => return Err((self, failure)),
        };
        // After the key, which took a while.
        let disk = self.folder.disk.as_ref();
        let now = OpenFiles::find(disk).map(|open| Asked::new(disk, open));
        if now.ok() != self.asked {
            return unlock(self);
        }
        match keep {
            Keep::OpenFiles => self.keep_open_files(),
            Keep::Vault => self.keep_vault(opened, password),
        }
    }

    fn keep_open_files(mut self: Box<Self>) -> Result<Opened, Failed> {
        // The vault may only go if this program can read what takes its place.
        if let Err(error) = read_files(&self.folder) {
            return Err((self, error.into()));
        }
        if let Err(error) = self.put_vault_aside("outside") {
            return Err((self, UnlockFailure::Io(DataFile::Vault, error)));
        }
        self.open_without_vault()
    }

    pub(super) fn open_without_vault<E: From<OpenError>>(
        self: Box<Self>,
    ) -> Result<Opened, (Box<Self>, E)> {
        reopen(self.folder, self.warnings).map_err(|(folder, error)| {
            let waiting = Self::new(folder, Vec::new(), None);
            (Box::new(waiting), error.into())
        })
    }

    /// Everything that the next start could take for a vault, to `vault.mrx.<why>-<time>`.
    /// The vault itself goes last: until then the folder stays locked.
    pub(super) fn put_vault_aside(&mut self, why: &str) -> io::Result<()> {
        let (disk, file) = (self.folder.disk.as_mut(), DataFile::Vault);
        let (name, copy) = (file.name(), copy_name(file.name()));
        let new = new_name(name);
        // Never the only one: the copy itself is there.
        let _ = disk.erase(&new_name(&copy));
        // Cut while it was written, too long, or a link: none of these counts as a vault.
        let whole = match disk.read(&new) {
            Err(error) if error.kind() == io::ErrorKind::FileTooLarge => false,
            found => found?.is_some_and(|new| file.is_whole(&new)),
        };
        if !whole || disk.is_link(&new)? {
            let _ = disk.erase(&new);
        }
        for name in [&copy, &new, name] {
            let moved = set_aside(disk, name, file, why);
            // An error can come after the rename has worked.
            if exists(disk, name)? {
                let stays = || io::ErrorKind::AlreadyExists.into();
                return Err(moved.err().unwrap_or_else(stays));
            }
        }
        // No error: if a name goes back, the next start asks for the password again.
        let _ = disk.sync_dir();
        Ok(())
    }

    fn keep_vault(
        self: Box<Self>,
        opened: Verified,
        password: &SecretString,
    ) -> Result<Opened, Failed> {
        let Self {
            folder,
            mut warnings,
            ..
        } = *self;
        let document = opened.document.clone();
        let mut store = opened.into_store(folder);
        if let Err(error) = store.put_open_files_aside(password, &mut warnings) {
            let waiting = Self::new(store.folder, warnings, None);
            return Err((Box::new(waiting), error));
        }
        warnings.extend(missing_secrets(&document));
        Ok(Opened::Ready(Box::new(store), document, warnings))
    }
}

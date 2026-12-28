//! What several transitions have in common.

use std::io;

use mrx_core::Document;
use secrecy::SecretString;

use super::unlock::Verified;
use super::vault::{Vault, VaultError};
use super::{MasterError, failed};
use crate::disk::{Disk, Erased, copy_name, new_name};
use crate::files::{DataFile, Sums};
use crate::leftovers::{OpenFiles, Remains, ShownFile, split, vault_remains};
use crate::store::{Store, StoreError, Warning, exists};

impl Store {
    /// Before the vault: after it nothing would look for these files any more. What the program
    /// itself has left goes without a question, unless something has come into it. `agreed` goes
    /// only as it was shown. Otherwise `FilesLeft`, and nothing more is deleted.
    pub(super) fn erase_former(
        &mut self,
        agreed: &[ShownFile],
        warnings: &mut Vec<Warning>,
    ) -> Result<(), MasterError> {
        let disk = self.folder.disk.as_mut();
        let Remains {
            unfinished,
            emptied,
        } = vault_remains(disk).map_err(failed)?;
        for name in unfinished {
            let erased = disk.erase(&name).map(Some);
            after_erasing(name, erased, warnings)?;
        }
        for name in emptied {
            let erased = disk.erase_if(&name, None);
            after_erasing(name, erased, warnings)?;
        }
        for file in agreed {
            let erased = file.erase(disk);
            after_erasing(file.name().to_owned(), erased, warnings)?;
        }
        Ok(())
    }

    /// Writes `vault.mrx.new` and opens it with the password.
    pub(super) fn write_vault(
        &mut self,
        bytes: &[u8],
        password: &SecretString,
        is_right: impl Fn(&Document, &Sums) -> bool,
    ) -> Result<(), MasterError> {
        let (disk, name) = (self.folder.disk.as_mut(), DataFile::Vault.name());
        let written = disk.write_new(name, bytes);
        let error = match written.and_then(|()| disk.read(&new_name(name))) {
            Ok(read) => match Vault::open(&read.unwrap_or_default(), password) {
                Ok((vault, document, _)) if is_right(&document, &vault.open_files) => return Ok(()),
                Err(VaultError::NoMemory) => MasterError::NoMemory,
                _ => failed(io::Error::other("it cannot be read back")),
            },
            Err(error) => failed(error),
        };
        Err(self.give_up(error))
    }

    /// Renames `vault.mrx.new`. The previous copy stays as it is: every transition has its
    /// own rule for it. After `RestartNeeded` nobody knows which vault the next start finds.
    pub(super) fn put_vault_in_place(
        &mut self,
        bytes: &[u8],
        warnings: &mut Vec<Warning>,
    ) -> Result<(), MasterError> {
        // The key took a while, and a synchronization can have brought another vault.
        if let Err(error) = self.vault_is_as_before() {
            return Err(self.give_up(error.into()));
        }
        let before = self.files.get(&DataFile::Vault);
        let (disk, name) = (self.folder.disk.as_mut(), DataFile::Vault.name());
        let was_link = disk.is_link(name).unwrap_or_default();
        let renamed = disk.rename(&new_name(name), name);
        // No error: the content is on the disk, and the next start finds it under either name.
        let _ = disk.sync_dir();
        // An error can come after the rename, too. These bytes were opened a moment ago.
        match disk.read(name) {
            Ok(Some(now)) if now == bytes => {
                if was_link {
                    warnings.push(Warning::LinkRemoved(name.to_owned()));
                }
                // A save that failed before this was sealed with the old key or list.
                self.attempts.clear();
                self.older.clear();
                Ok(())
            }
            Ok(now) if now.as_ref() == before => {
                let gone = || io::ErrorKind::NotFound.into();
                Err(self.give_up(failed(renamed.err().unwrap_or_else(gone))))
            }
            Ok(_) | Err(_) => {
                self.restart_needed = true;
                Err(StoreError::RestartNeeded.into())
            }
        }
    }

    fn vault_is_as_before(&mut self) -> Result<(), StoreError> {
        let vault = DataFile::Vault;
        if self.vault.is_some() {
            return self.check(vault);
        }
        for theirs in [vault.name().to_owned(), copy_name(vault.name())] {
            let there = exists(self.folder.disk.as_ref(), &theirs);
            if there.map_err(|error| StoreError::Io(vault, error))? {
                return Err(StoreError::ChangedOutside(vault));
            }
        }
        Ok(())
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

    /// The vault with this list is there: what matches it goes, but only while it does.
    pub(super) fn erase_open_files(&mut self, list: &Sums, warnings: &mut Vec<Warning>) {
        let disk = self.folder.disk.as_mut();
        match OpenFiles::find(disk) {
            Ok(open) if open.match_list(list) => open.erase_unchanged(disk, warnings),
            // One has just changed. The next start asks what to do.
            Ok(open) => warnings.extend(open.data().into_iter().map(Warning::OpenFileLeft)),
            Err((file, _)) => warnings.push(Warning::OpenFileLeft(file.name().to_owned())),
        }
    }
}

/// None: there is something else in it now.
fn after_erasing(
    name: String,
    erased: io::Result<Option<Erased>>,
    warnings: &mut Vec<Warning>,
) -> Result<(), MasterError> {
    match erased {
        Ok(Some(Erased::Data)) => {}
        Ok(Some(Erased::LinkOnly)) => warnings.push(Warning::LinkRemoved(name)),
        Ok(None) => return Err(MasterError::FilesLeft(vec![name])),
        Err(error) => {
            let file = split(&name).map_or(DataFile::Connections, |(file, _)| file);
            return Err(StoreError::Io(file, error).into());
        }
    }
    Ok(())
}

/// Turning off has written some of the open files, but the vault with their list has lost its
/// rename. It has the same content, so the rename is done again: without the list a part of
/// the open files would look like somebody else's.
pub(super) fn finish_turning_off(
    disk: &mut dyn Disk,
    opened: &Verified,
    open: &OpenFiles,
) -> io::Result<bool> {
    let name = DataFile::Vault.name();
    let new = new_name(name);
    if disk.is_link(&new)? {
        return Ok(false);
    }
    let found = match disk.read(&new) {
        // No vault of this program.
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => None,
        // It can be the one with the list, so a question now would offer a part of the files.
        found => found?,
    };
    let found = found.and_then(|bytes| opened.vault.open_same(&bytes));
    let is_ours =
        found.is_some_and(|(document, list)| document == opened.document && open.match_list(&list));
    // The key took a while, and a synchronization can have brought another vault.
    if is_ours && disk.read(name)?.as_ref() == Some(&opened.bytes) {
        disk.rename(&new, name)?;
        // No error: if the rename is lost again, the next start does the same.
        let _ = disk.sync_dir();
    }
    Ok(is_ours)
}

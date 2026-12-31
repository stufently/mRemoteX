//! The open files that turning off writes over, and that go again if it fails.

use std::io;

use super::super::{MasterError, no_master_password};
use crate::files::DataFile;
use crate::leftovers::{OpenFiles, has_content, left, split};
use crate::store::{Store, StoreError};

impl Store {
    /// What is next to the vault would be written over. Leftovers of this program go, and
    /// anything else is somebody else's: the next start asks about it.
    pub(super) fn erase_own_open_files(&mut self) -> Result<(), MasterError> {
        let io = |(file, error)| StoreError::Io(file, error);
        let vault = self.vault.as_ref().ok_or_else(no_master_password)?;
        let disk = self.folder.disk.as_mut();
        let open = OpenFiles::find(disk).map_err(io)?;
        if let Some(name) = open.first_other(&vault.open_files) {
            let file = split(name).map_or(DataFile::Connections, |(file, _)| file);
            return Err(StoreError::ChangedOutside(file).into());
        }
        let names: Vec<_> = open
            .names()
            .map(|(file, name)| (file, name.to_owned()))
            .collect();
        if names.is_empty() {
            return Ok(());
        }
        let ours = open.contents().clone();
        // Somebody else can write one of them meanwhile.
        open.erase_unchanged(disk, &mut Vec::new());
        let Some((file, name)) = names.into_iter().find(|(_, name)| has_content(disk, name)) else {
            return Ok(());
        };
        let ours = ours.get(&name).map(|content| &content.sum);
        // Nobody has looked at what an interrupted write has left.
        let is_other = !name.ends_with(".new")
            && matches!(disk.fingerprint(&name), Ok(now) if now.as_ref() != ours);
        Err(match is_other {
            true => StoreError::ChangedOutside(file).into(),
            false => {
                let error = io::Error::other("an old file cannot be deleted");
                StoreError::Io(file, error).into()
            }
        })
    }

    /// The open files go again, but only while the vault that has the same is there. What
    /// stays is in its list, and the next unlock erases it. Until then a person must know.
    pub(super) fn take_back(&mut self, reason: MasterError) -> MasterError {
        if self.check(DataFile::Vault).is_ok() {
            // The reason stays the first error. What matters of this one is what is still there.
            let _ = self.erase_own_open_files();
        }
        let disk = self.folder.disk.as_ref();
        let list = self.vault.as_ref().map(|vault| &vault.open_files);
        let files: Vec<_> = list.into_iter().flat_map(|list| left(disk, list)).collect();
        if files.is_empty() {
            return reason;
        }
        let reason = Box::new(reason);
        MasterError::StillOpen { reason, files }
    }
}

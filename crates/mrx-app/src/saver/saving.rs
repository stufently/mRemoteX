//! Saving, once the store is open.

use mrx_store::{DataFile, Part, Store, StoreError, Warning, copy_name};

use super::folder::{Folder, Held};
use super::{NotSaved, Saved};
use crate::strings;

impl Folder {
    /// None: there is no store.
    pub(super) fn save(&mut self, part: Part) -> Option<Result<Vec<Warning>, NotSaved>> {
        let saved = self.store()?.save(part);
        Some(saved.map_err(|error| self.not_saved(error)))
    }

    pub(super) fn keep_mine(&mut self, file: DataFile) -> Option<Saved> {
        let kept = self.store()?.keep_mine(file);
        Some(kept.map_err(|error| self.not_saved(error)))
    }

    pub(super) fn new_secrets(&mut self) -> Option<Saved> {
        let done = self.store()?.start_new_secrets();
        Some(
            done.map_err(|error| NotSaved::Failed(strings::file_failed(DataFile::Secrets, &error))),
        )
    }

    fn store(&mut self) -> Option<&mut Store> {
        match &mut self.held {
            Held::Ready(store) => Some(store),
            _ => None,
        }
    }

    fn not_saved(&self, error: StoreError) -> NotSaved {
        match error {
            StoreError::ChangedOutside(file) => {
                let there = |name: &str| self.path.join(name).exists();
                let copy = Some(copy_name(file.name()));
                NotSaved::Outside {
                    file,
                    only_copy: copy.filter(|copy| !there(file.name()) && there(copy)),
                }
            }
            StoreError::RestartNeeded => NotSaved::RestartNeeded,
            StoreError::SecretsUnreadable => NotSaved::SecretsUnreadable,
            error => NotSaved::Failed(error.to_string()),
        }
    }
}

//! Saving, once the store is open.

use std::mem::discriminant;

use mrx_store::{DataFile, Part, Store, StoreError, Warning, copy_name};

use super::folder::{Folder, Held};
use crate::strings;

/// Why a save was refused. The changes are only in memory.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotSaved {
    /// Another program has changed the file. `only_copy`: there is no such file, but this copy
    /// of it, which this program has not written.
    Outside {
        file: DataFile,
        only_copy: Option<String>,
    },
    /// Nothing can be saved until the program is started again.
    RestartNeeded,
    /// The passwords of another account are in the way.
    SecretsUnreadable,
    /// Trying again can help.
    Failed(String),
}

pub type Saved = Result<(), NotSaved>;

impl Folder {
    /// None: there is no store.
    pub(super) fn save(&mut self, part: Part) -> Option<Result<Vec<Warning>, NotSaved>> {
        let kind = discriminant(&part);
        let saved = self.store()?.save(part);
        self.failed.retain(|failed| *failed != kind);
        if saved.is_err() {
            self.failed.push(kind);
        }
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

    pub(super) fn store(&mut self) -> Option<&mut Store> {
        match &mut self.held {
            Held::Ready(store) => Some(store),
            _ => None,
        }
    }

    pub(super) fn not_saved(&self, error: StoreError) -> NotSaved {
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

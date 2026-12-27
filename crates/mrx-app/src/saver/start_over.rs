//! The list of files that a new start without the password deletes.

use mrx_store::LockedStore;

use super::folder::{Folder, Held};
use super::found::{Found, Step};
use crate::strings;

impl Folder {
    pub(super) fn ask_to_start_over(
        &mut self,
        store: Box<LockedStore>,
        note: Option<String>,
    ) -> Step {
        // The whole list: an agreement counts only for what is in the files now.
        match store.open_files() {
            Ok(files) => {
                self.held = Held::Locked(store, None);
                let found = Found::StartOver(self.asked(files));
                Step { found, note }
            }
            Err(error) => Step {
                found: self.locked(store, false),
                note: Some(strings::folder_not_read(&error)),
            },
        }
    }
}

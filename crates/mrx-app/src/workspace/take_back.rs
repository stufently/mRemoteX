//! A change that must be on the disk or not be there at all, such as an import: the next save
//! would fail for the same reason.

use gpui_kit::Context;
use mrx_core::{Before, Tree};

use super::Workspace;
use crate::saver::Saved;

impl Workspace {
    /// The save that was sent last, for `end_of_save`.
    pub fn last_save(&self) -> u64 {
        self.sent
    }

    /// None: it is still on its way. A later save of the document counts for it, too.
    pub fn end_of_save(&self, number: u64) -> Option<Saved> {
        let failed = self.unsaved.as_ref().map(|trouble| trouble.reason.clone());
        (self.done >= number).then(|| failed.map_or(Ok(()), Err))
    }

    /// As `Document::take_back`, with a save. The session is not touched, as after "Delete".
    pub fn take_back(&mut self, before: Before, after: &Tree, cx: &mut Context<Self>) -> bool {
        if !self.document.take_back(before, after) {
            return false;
        }
        // A window that is to close stays: the user must learn that the change is gone.
        self.has_failed = true;
        // The error can have come after the new file was in place.
        self.save(cx);
        true
    }
}

//! What the server of a tab wants on the clipboard.

use gpui_kit::{App, Window};
use mrx_term::Copied;

use super::SessionTab;

impl SessionTab {
    /// Whether somebody can see the tab, in the window that is in use.
    pub fn watch(&mut self, is_watched: bool, window: &Window, cx: &mut App) {
        if self.shared.copies.watch(is_watched) {
            self.from_server.appears(window, cx);
        }
    }

    pub fn take_copied(&self) -> Option<Copied> {
        self.shared.copies.take()
    }

    pub(super) fn forget_copied(&mut self) {
        self.from_server.forget();
        self.shared.copies.take();
    }
}

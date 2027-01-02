//! Which row has what is on the screen.

use gpui_kit::SharedString;

use super::{Builder, folders_of};
use crate::strings;
use crate::tree_view::branches::RowId;

impl Builder<'_> {
    /// The row itself, or the one that can be seen in its place.
    pub(super) fn place_of(&self, current: RowId) -> RowId {
        let server = current.node();
        let folders = folders_of(self.tree, server);
        if let Some(closed) = folders.filter(|id| !self.open.contains(id)).last() {
            return RowId::Node(closed);
        }
        let is_there = self.branch(server).is_some_and(|branch| match current {
            RowId::Session(_, key) => branch.sessions.iter().any(|session| session.key == key),
            RowId::Tab(_, id) => branch.tabs.iter().any(|tab| tab.id == id),
            RowId::Node(_) | RowId::Agent(..) => false,
        });
        match is_there && !self.below.folded.contains(&server) {
            true => current,
            false => RowId::Node(server),
        }
    }

    /// The label of a row with what the mark on it says.
    pub(super) fn spoken(&self, row: RowId, label: impl Into<SharedString>) -> SharedString {
        let label = label.into();
        match self.here == Some(row) {
            true => strings::row_with_caption(&label, strings::CURRENT_TAB).into(),
            false => label,
        }
    }
}

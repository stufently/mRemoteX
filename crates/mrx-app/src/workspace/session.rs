//! What the window remembers for the next start.

use gpui_kit::Context;
use mrx_core::NodeId;

use super::Workspace;

impl Workspace {
    /// The folders that are open in the tree. Nothing saves them yet: that is task 14.
    pub fn set_expanded(&mut self, folders: Vec<NodeId>, cx: &mut Context<Self>) {
        self.document.session.expanded = folders;
        cx.notify();
    }
}

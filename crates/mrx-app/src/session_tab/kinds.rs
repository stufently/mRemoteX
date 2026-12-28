//! What a tab is for, and how it is doing.

use std::sync::Arc;

use gpui_kit::SharedString;
use mrx_core::SavedTab;
use mrx_ssh::HostId;

use crate::logins::TabPrompt;

pub enum TabState {
    /// It was open at the end of the last start. Nothing connects before the user wants it.
    Waiting,
    Connecting,
    Connected,
    /// The session is over, for this reason. The last output stays.
    Ended(SharedString),
}

/// What a tab is for.
pub struct Origin {
    pub saved: SavedTab,
    /// The name in the tree, the host or the shell.
    pub name: String,
    /// None: a local shell.
    pub host: Option<HostId>,
}

/// A login that is on its way.
pub struct Login {
    pub prompt: Arc<TabPrompt>,
    /// Typed into the shell when there is one.
    pub command: Option<String>,
    /// The user wants a quick connection in the tree.
    pub to_tree: bool,
}

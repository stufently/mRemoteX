//! How far a tab is with its session.

use mrx_core::SavedTab;

use crate::session_tab::SessionTab;

pub struct TmuxTab {
    /// The session was created, but not all of it was done. For the next connection.
    pub incomplete: bool,
}

impl TmuxTab {
    /// None: this tab is for something else.
    pub fn of(saved: &SavedTab) -> Option<Self> {
        matches!(saved, SavedTab::Tmux { .. }).then_some(Self { incomplete: false })
    }
}

impl SessionTab {
    /// The process of the client on the server.
    pub fn client_pid(&self) -> Option<u32> {
        None
    }
}

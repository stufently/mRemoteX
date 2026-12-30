//! The window that sets up the status of agents on a server.

use gpui_kit::{App, Entity, Window};
use mrx_core::NodeId;

use crate::tmux::Sessions;
use crate::workspace::Workspace;

#[allow(dead_code)]
pub struct AgentSetup;

/// The window that was opened last.
#[cfg(test)]
pub fn last() -> gpui_kit::WeakEntity<AgentSetup> {
    gpui_kit::WeakEntity::new_invalid()
}

pub fn open(
    _server: NodeId,
    _name: &str,
    _sessions: &Entity<Sessions>,
    _workspace: &Entity<Workspace>,
    _window: &mut Window,
    _cx: &mut App,
) {
}

impl AgentSetup {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        false
    }
}

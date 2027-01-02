//! What the tree tells the window.

use mrx_core::NodeId;
use mrx_tmux::SessionKey;
use mrx_tmux::pane::PaneTarget;

/// What the window has to do.
pub enum TreeRequest {
    Open(NodeId),
    ReplaceKey(NodeId),
    OpenSession(NodeId, SessionKey),
    OpenAgent(NodeId, SessionKey, PaneTarget),
    /// With an agent that has no session of tmux.
    OpenTab(u64),
    /// The next agent that waits on this server or in this folder.
    OpenWaiting(NodeId),
    EndSession(NodeId, SessionKey),
    NewSession(NodeId),
    AgentStatus(NodeId),
    /// The tree and the properties.
    HideSide,
    ShowSide,
    HideProperties,
    ShowProperties,
}

/// Another node is selected, or none. For a session it is the server.
pub struct Selected(pub Option<NodeId>);

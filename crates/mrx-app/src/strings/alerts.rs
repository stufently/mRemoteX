//! Notifications of Windows and the number on the taskbar button. Windows keeps the notifications,
//! so there is nothing in them that an agent has written.

use mrx_core::Agent;

use super::agent_name;
use crate::visible::short_text;

pub const NOTIFICATIONS: &str = "Windows notification when an agent needs your answer";
pub const NOTIFICATIONS_NOTE: &str = "Only while this window is not in use, and after a few seconds. The number on the taskbar \
     button is always there.";
pub const ALERT_FOR_SEVERAL: &str = "A click shows the one that waits longest.";
pub const IN_QUICK_CONNECTION: &str = "In a quick connection";
pub const ALERT_AGENT_GONE: &str =
    "The agent of this notification was not found. Is its server still connected?";
pub const ALERT_BEHIND_DIALOG: &str = "Close the open dialog first. Then \"Next waiting agent\" in \
     the menu over the tree shows the agent.";

pub fn agent_waits(agent: Agent) -> String {
    format!("{} is waiting", agent_name(agent))
}

pub fn agents_wait(count: usize) -> String {
    match count {
        1 => "1 agent is waiting".to_owned(),
        _ => format!("{count} agents are waiting"),
    }
}

pub fn session_at(session: &str, server: &str) -> String {
    format!("{} on {}", short_text(session), short_text(server))
}

/// Two characters have room there. None: there is no number.
pub fn number_on_button(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=9 => Some(count.to_string()),
        _ => Some("9+".to_owned()),
    }
}

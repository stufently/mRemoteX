//! Notifications of Windows and the number on the taskbar button. The titles are ours; the text can
//! be what an agent or a program has written.

use mrx_core::Agent;

use super::agent_name;
use crate::alerts::Permission;
use crate::visible::{cut_text, short_text};

const SESSION_CHARS: usize = 30;

pub const NOTIFICATIONS: &str = "Windows notifications from agents and programs";
pub const NOTIFICATIONS_NOTE: &str = "Only about a tab that you do not see. A question of an agent \
     has to wait for a few seconds first. The number on the taskbar button is always there.";
pub const NOTIFY_ENDED: &str = "When an agent has finished";
pub const NOTIFY_MESSAGES: &str = "Messages of programs in the tabs (OSC 9, OSC 777)";
pub const NOTIFY_TEXT: &str = "Show what the agent says: its question or its last answer";
pub const NOTIFY_ANSWER: &str = "Answer from the notification";
/// A button of a notification.
pub const OPEN_AGENT: &str = "Open";
pub const QUESTION_CHANGED: &str = "The question has changed. Nothing was sent.";
pub const ANSWER_NOT_SENT: &str = "The answer was not sent: the server has no connection.";
pub const ANSWER_UNKNOWN: &str = "Nobody knows whether the answer has arrived. Look at the agent \
     before you answer again.";
pub const ALERT_FOR_SEVERAL: &str = "A click shows the one that waits longest.";
pub const ENDS_OF_SEVERAL: &str = "A click shows one of them.";
pub const IN_QUICK_CONNECTION: &str = "In a quick connection";
pub const ALERT_PLACE_GONE: &str =
    "The agent or the tab of this notification was not found. Is its server still connected?";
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

pub fn agent_has_ended(agent: Agent, has_failed: bool) -> String {
    let agent = agent_name(agent);
    match has_failed {
        true => format!("{agent} has stopped with an error"),
        false => format!("{agent} has finished"),
    }
}

/// Of several agents.
pub fn agents_have_ended(count: usize, failed: usize) -> String {
    match failed {
        0 => format!("{count} agents have finished"),
        _ => format!("{count} agents have stopped, {failed} with an error"),
    }
}

/// None: a tab without a name.
pub fn message_from(tab: Option<&str>) -> String {
    format!("Message from {}", tab.unwrap_or("a quick connection"))
}

/// For the settings. None: Windows shows them, or nobody knows.
pub fn windows_refuses(permission: Permission) -> Option<&'static str> {
    match permission {
        Permission::Unasked | Permission::Given | Permission::Unknown(_) => None,
        Permission::OffForUser => {
            Some("Windows shows none: notifications are off in the settings of Windows.")
        }
        Permission::OffForProgram => {
            Some("Windows shows none: they are off for mRemoteX in the settings of Windows.")
        }
        Permission::OffByPolicy | Permission::OffByManifest => {
            Some("Windows shows none: a policy of this computer turns them off.")
        }
    }
}

/// Before the text of the agent there.
pub fn alert_at(what: &str, place: &str) -> String {
    format!("{what}: {place}")
}

/// Anybody on the server can name a session. It must not push the name that the user has given to
/// the server out of sight.
pub fn session_at(session: &str, server: &str) -> String {
    let words: Vec<_> = session.split_whitespace().collect();
    let session = cut_text(&words.join(" "), SESSION_CHARS);
    format!("{session} on {}", short_text(server))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anybody on the server can name a session.
    #[test]
    fn a_session_never_hides_its_server() {
        let long = "x".repeat(99);
        let cut = format!("{}… on web-01", "x".repeat(30));
        let blanks = format!("build{}now", " \u{3000}\t".repeat(40));
        for (session, expected) in [
            ("billing", "billing on web-01"),
            (&long, &cut),
            (&blanks, "build now on web-01"),
        ] {
            assert_eq!(session_at(session, "web-01"), expected);
        }
    }
}

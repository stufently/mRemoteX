//! Tabs with sessions of tmux.

use mrx_core::SavedSession;
use mrx_ssh::{ExecError, HostId};
use mrx_tmux::poll::PollProblem;

use super::address;
use crate::tmux::Unknown;
use crate::visible::visible_text;

pub const LOOKING_FOR_SESSION: &str = "Looking for the session…";
pub const WAITING_FOR_ANSWER: &str = "Waiting for your answer…";
pub const LOOKING_AFTER_SESSION: &str = "Looking whether the session is still there…";
pub const SESSION_INCOMPLETE: &str = "The session was created, but the command was not typed.";
pub const NEW_SESSION: &str = "New session…";

pub const SHOW_SESSION_TITLE: &str = "Connect to this session?";
pub const SESSION_WILL_END: &str =
    "tmux on this server ends the session when the last window on it closes.";
/// tmux did not say whether it does.
pub const SESSION_CAN_END: &str =
    "tmux on this server can end the session when the last window on it closes.";

// How it has ended.
pub const DETACHED: &str = "Detached.";
pub const DETACHED_LINE: &str = "Detached. Press Enter to connect again.";
pub const SESSION_HAS_ENDED: &str = "The session has ended.";
pub const SESSION_UNKNOWN: &str =
    "tmux has ended. It is not known whether the session is still there.";
pub const SESSION_LEFT_ALONE: &str = "Not connected: the session was left alone.";
pub const ACCOUNT_CHANGED: &str = "The address or the user of this server has changed.";

/// `name` is safe to show.
pub fn session_is_gone(name: &str) -> String {
    format!("The session \"{name}\" has ended.")
}

/// Two users of one server can have sessions with the same name.
pub fn session_on(session: &SavedSession) -> String {
    let [name, user] = [&session.name, &session.user].map(|text| visible_text(text));
    let address = address(&HostId::new(&session.host, session.port));
    format!("{name} on {user}@{address}")
}

/// The last line of a terminal. The reason is a sentence.
pub fn reason_line(reason: &str) -> String {
    format!("{reason} Press Enter to try again.")
}

pub fn no_sessions(problem: Unknown) -> &'static str {
    match problem {
        Unknown::Answer(PollProblem::NoTmux) => "tmux is not installed on this server.",
        Unknown::Answer(PollProblem::TooOld) => "tmux on this server is older than 3.0.",
        Unknown::Answer(PollProblem::NotAllowed) => "This user may not use tmux on this server.",
        Unknown::Answer(PollProblem::Garbled) | Unknown::Command(ExecError::TooLong) => {
            "The answer of the server about its sessions makes no sense."
        }
        Unknown::Command(ExecError::Timeout) => "The server did not list its sessions in time.",
        Unknown::Command(ExecError::NoChannel | ExecError::Lost) => {
            "The server runs no command that lists its sessions."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_named_with_its_login() {
        let on = |host: &str, user: &str| {
            session_on(&SavedSession {
                pid: 1,
                start: 2,
                id: 3,
                created: 4,
                name: "bil\u{202e}ling".into(),
                host: host.into(),
                port: 2222,
                user: user.into(),
            })
        };
        let shown = on("web-01.example", "ad\u{202e}min");
        assert_eq!(
            shown,
            "bil\u{fffd}ling on ad\u{fffd}min@web-01.example:2222"
        );
        assert_eq!(on("::1", "root"), "bil\u{fffd}ling on root@[::1]:2222");
    }
}

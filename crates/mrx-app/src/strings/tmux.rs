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
pub const DETACHED_LINE: &str = "Detached. Press Enter to connect again, Ctrl+D to close the tab.";
pub const SESSION_HAS_ENDED: &str = "The session has ended.";
pub const SESSION_UNKNOWN: &str =
    "tmux has ended. It is not known whether the session is still there.";
pub const SESSION_LEFT_ALONE: &str = "Not connected: the session was left alone.";
pub const ACCOUNT_CHANGED: &str = "The address or the user of this server has changed.";

// Without a person.
pub const LOST: &str = "Connection lost";
pub const WAITING_FOR_TURN: &str = "Waiting for another login.";
pub const SAVED_PASSWORD_REFUSED: &str =
    "Not connected: the server has refused the saved password.";
pub const ANOTHER_LOGIN_FAILED: &str = "Not connected: another login to this server has failed.";

/// `why` is a sentence without its full stop. It can be long and lose its end, so it comes last.
pub fn trying_again(why: &str, seconds: u128) -> String {
    format!("Trying again in {seconds} s. {why}.")
}

/// `why` is a sentence without its full stop.
pub fn turn_after(why: &str) -> String {
    format!("{WAITING_FOR_TURN} {why}.")
}

// In the tree.
pub const SESSION_OPEN: &str = "open";
pub const SESSION_IN_USE: &str = "in use";
pub const SESSION_OPEN_HINT: &str = "Open in a tab here";
pub const SESSION_IN_USE_HINT: &str = "In use: someone else is connected";
/// Of the row with what is on the screen, for a screen reader.
pub const CURRENT_TAB: &str = "current tab";
/// After an agent that has no session.
pub const IN_TAB: &str = "tab";
pub const DISCONNECTED: &str = "disconnected";
pub const NO_DATA: &str = "no data";
pub const PIN: &str = "Pin";
pub const UNPIN: &str = "Unpin";
/// Of a session that stands first under its server.
pub const PINNED: &str = "pinned";
pub const END_SESSION: &str = "End session…";
pub const END: &str = "End session";
/// tmux has said that it does so.
pub const END_CAN_END_ALL: &str = "This can end all other sessions too: tmux on this server ends \
     with all of them as soon as no window shows one (exit-unattached).";

/// A row for a screen reader. `name` is safe to show.
pub fn row_with_caption(name: &str, caption: &str) -> String {
    format!("{name}, {caption}")
}

/// `name` is safe to show.
pub fn end_question(name: &str) -> String {
    format!("End the session \"{name}\"?")
}

/// `server` is safe to show.
pub fn end_text(server: &str, windows: u32) -> String {
    let windows = match windows {
        1 => "1 window".to_owned(),
        windows => format!("{windows} windows"),
    };
    format!(
        "It is on the server \"{server}\" and has {windows}. The programs in it are ended. This \
         cannot be undone."
    )
}

/// None: nobody else would lose it.
pub fn others_text(others: u32) -> Option<String> {
    match others {
        0 => None,
        1 => Some("One other connection shows this session now.".to_owned()),
        others => Some(format!("{others} other connections show this session now.")),
    }
}

/// `name` is safe to show.
pub fn session_not_ended(name: &str) -> String {
    format!("The session \"{name}\" was not ended: no connection can run the command.")
}

/// `name` is safe to show.
pub fn ending_unchecked(name: &str) -> String {
    format!(
        "The session \"{name}\" was not ended: the server did not say what is in it now. Try it \
         again."
    )
}

/// `name` is safe to show.
pub fn ending_takes_more(name: &str) -> String {
    format!(
        "The session \"{name}\" was not ended: more would go with it now than the question has \
         said."
    )
}

/// `name` is safe to show.
pub fn ending_unknown(name: &str) -> String {
    format!(
        "It is not known whether the session \"{name}\" has ended. If it is still there, the tree \
         shows it."
    )
}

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
    format!("{reason} Press Enter to try again, Ctrl+D to close the tab.")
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
    fn a_question_counts_what_goes() {
        assert!(end_text("web-01", 1).contains("has 1 window."));
        assert!(end_text("web-01", 3).contains("has 3 windows."));
        let others = [0, 1, 2].map(others_text);
        assert_eq!(others[0], None);
        assert!(
            others[1]
                .as_ref()
                .unwrap()
                .starts_with("One other connection shows")
        );
        assert!(
            others[2]
                .as_ref()
                .unwrap()
                .starts_with("2 other connections show")
        );
    }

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

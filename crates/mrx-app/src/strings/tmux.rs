//! Tabs with sessions of tmux.

use mrx_ssh::ExecError;
use mrx_tmux::poll::PollProblem;

use crate::tmux::Unknown;

pub const LOOKING_FOR_SESSION: &str = "Looking for the session…";
pub const WAITING_FOR_ANSWER: &str = "Waiting for your answer…";
pub const LOOKING_AFTER_SESSION: &str = "Looking whether the session is still there…";
pub const SESSION_INCOMPLETE: &str = "The session was created, but the command was not typed.";
pub const NEW_SESSION: &str = "New session…";

pub const SHOW_SESSION_TITLE: &str = "Connect to this session?";
pub const SESSION_CAN_END: &str =
    "tmux on this server ends the session when the last window on it closes.";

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

/// `name` is safe to show, and so is `address`.
pub fn session_on(name: &str, address: &str) -> String {
    format!("{name} on {address}")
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

//! A new session of tmux: its window, and how its creation goes.

use mrx_core::Agent;
use mrx_tmux::create::{BadName, CreateProblem};
use mrx_tmux::poll::PollProblem;

use super::no_sessions;
use crate::tmux::Unknown;
use crate::visible::{visible, visible_text};

pub const SESSION_NAME: &str = "Name";
pub const SESSION_FOLDER: &str = "Folder";
pub const HOME_FOLDER: &str = "Home folder";
pub const LAST_FOLDERS: &str = "Folders of the last sessions";
pub const RUN: &str = "Run";
pub const CREATE: &str = "Create";
/// tmux has said that it does so.
pub const NEW_SESSION_CAN_END: &str = "tmux on this server ends with all its sessions as soon as \
     no window shows one of them (exit-unattached). The new session can end before you see it.";

pub const CREATING_SESSION: &str = "Creating the session…";
pub const CREATION_UNKNOWN: &str =
    "It is not known whether the session was created. Look in the tree.";
/// The last line of the terminal. Enter creates nothing, it opens the window.
pub const CREATION_UNKNOWN_LINE: &str = "It is not known whether the session was created. Look in \
     the tree. Press Enter to see what you typed.";
pub const NO_CREATION: &str = "Nothing was created: the server runs no command.";

/// `server` is safe to show.
pub fn new_session_on(server: &str) -> String {
    format!("New session on {server}")
}

/// None: only the shell.
pub fn run(agent: Option<Agent>) -> &'static str {
    match agent {
        None => "Shell",
        Some(Agent::Claude) => "Claude",
        Some(Agent::Codex) => "Codex",
        Some(Agent::Antigravity) => "Antigravity",
        Some(Agent::Qwen) => "Qwen",
        Some(Agent::OpenCode) => "OpenCode",
    }
}

// In the settings.
pub const LAUNCH: &str = "Commands for new tmux sessions";
pub const LAUNCH_NOTE: &str = "Run in the shell of the new session. An empty field: the default.";
pub const LAUNCH_TOO_LONG: &str = "Not used: a command can have up to 4096 bytes.";

/// For a screen reader.
pub fn launch_label(agent: Agent) -> String {
    format!("Command for {}", run(Some(agent)))
}

pub fn bad_name(bad: BadName) -> String {
    match bad {
        BadName::Empty => "Give the session a name.".to_owned(),
        BadName::TooLong => "A name can have up to 100 characters.".to_owned(),
        BadName::Character(c) => format!("A name cannot have \"{}\" there.", visible(c)),
    }
}

pub fn creation_problem(problem: &CreateProblem) -> String {
    match problem {
        CreateProblem::BadName(bad) => return bad_name(*bad),
        CreateProblem::NameTaken => "There is already a session with this name.",
        CreateProblem::NoFolder => {
            "There is no such folder on the server, or this user may not open it."
        }
        CreateProblem::NoTmux => no_sessions(Unknown::Answer(PollProblem::NoTmux)),
        CreateProblem::TmuxEnded => {
            "tmux on the server was just ending, so nothing was created. Try it again."
        }
        CreateProblem::Refused(reason) if reason.is_empty() => {
            "The server refused to create the session."
        }
        CreateProblem::Refused(reason) => {
            return format!("The server refused: {}", visible_text(reason));
        }
        CreateProblem::Unknown => CREATION_UNKNOWN,
    }
    .to_owned()
}

/// `name` is safe to show.
pub fn session_ended_at_once(name: &str) -> String {
    format!(
        "The session \"{name}\" was created, but it has ended at once. tmux on this server may be \
         set to end when no window shows a session (exit-unattached)."
    )
}

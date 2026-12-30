//! What a change of the settings of agents does, and what has become of it.

use mrx_agent_setup::write::{COPY, Written};
use mrx_core::Agent;

use super::{SCRIPT_PATH, agent_name};

pub const NEW_FILE: &str = "This file is new. It gets:";
pub const NEW_LINES: &str = "These lines are added. Older ones of this program go away:";
pub const LINES_GO: &str = "Only the entries of this program go away.";
pub const FILE_GOES: &str = "The whole file goes away, and no copy stays: this program has made \
     it, and nobody has changed it since.";
pub const COPIES_STAY: &str = "Copies from before stay on the server.";
pub const SCRIPT_COMES: &str = "The script that these entries run:";
pub const SCRIPT_GOES: &str = "The script goes away: no agent needs it any more.";
pub const SCRIPT_BECOMES_COPY: &str = "If one is there that somebody has changed, or one of another \
     version, it stays as agent-status.sh.mremotex-<date>.";
pub const OWN_FILES: &str = "What the program needs for this work:";
pub const FOLDERS_COME: &str = "~/.mremotex/folders: the list of the folders that it makes for new \
     files. It is only there if one of them was missing.";
pub const FOLDERS_GO: &str = "~/.mremotex/folders: the list of the folders that it has made. Those \
     that are empty go away now, and the list goes with the last one.";
pub const LOCK: &str = "~/.mremotex/lock: only while it writes, so that no other one does. One that \
     was left behind gets the name lock-<mark> and goes away.";
pub const NEW_NAME: &str = "<file>.mremotex-new: next to each file, only while it is written.";
pub const NAME_FOR_A_MOMENT: &str = "<file>.mremotex-<date>: a file without a copy has this name \
     for a moment before it goes away.";
pub const NOTHING_WRITTEN: &str =
    "Nothing was written: no connection to this server can run the command.";
pub const END_UNKNOWN: &str = "It is not known what was written. Look again as soon as the server \
     is connected.";

/// For a screen reader. The text is safe to show.
pub fn added_line(number: usize, text: &str) -> String {
    format!("Added line {number}: {text}")
}

/// The same for the script.
pub fn script_line(number: usize, text: &str) -> String {
    format!("Script line {number}: {text}")
}

/// The name is safe to show. The server chooses the date.
pub fn copy_of_file(name: &str) -> String {
    format!("Before that the file is copied to {name}{COPY}<date>.")
}

/// The same for a file that goes away.
pub fn file_becomes_copy(name: &str) -> String {
    format!(
        "The whole file goes away. This program has made it, but it was changed since, so it stays \
         as {name}{COPY}<date>."
    )
}

/// `real` is safe to show.
pub fn behind_link(real: &str) -> String {
    format!("It is a link. The file behind it changes: {real}")
}

/// What the person has to do now.
pub fn is_set_up(agent: Agent) -> String {
    let name = agent_name(agent);
    match agent {
        Agent::Claude | Agent::OpenCode => {
            format!("{name} is set up. It notices this by itself.")
        }
        Agent::Qwen | Agent::Antigravity => {
            format!("{name} is set up. Restart it where it is running.")
        }
        Agent::Codex => format!(
            "{name} is set up. Restart it and confirm the hooks in its window. Until then it has \
             no status."
        ),
    }
}

pub fn is_removed(agent: Agent) -> String {
    format!("{}: the entries are gone.", agent_name(agent))
}

pub fn script_missing(agent: Agent) -> String {
    let name = agent_name(agent);
    format!("{name} has its entries, but {SCRIPT_PATH} was not written. It has no status.")
}

pub fn script_stays() -> String {
    format!("{SCRIPT_PATH} is still there.")
}

pub fn script_gone() -> String {
    format!("{SCRIPT_PATH} is gone.")
}

/// After a removal that a change has stopped in the last moment. The name is safe to show.
pub fn copy_can_be_left(name: &str) -> String {
    format!("Its text from before can be next to it, in {name}{COPY}<date>.")
}

/// `path` is safe to show. `is_open`: the server did not say how far it has come.
pub fn not_written(agent: Agent, path: &str, written: Written, is_open: bool) -> String {
    let why = match written {
        Written::Changed => {
            "not changed as shown, because the file is another one now. Look at the lines below \
             and try it again."
        }
        Written::Failed if is_open => {
            "nothing has changed so far, but the server did not say that it has ended. Look again \
             in a minute."
        }
        Written::Failed => {
            "not changed. The server could not write the file: a right or room on the disk is \
             missing."
        }
        Written::Busy => {
            "not changed. Another window or another computer is writing on this server now. Try it \
             again in a minute. If it stays like this, look what ~/.mremotex/lock is there: a link \
             in its place is not from this program."
        }
        // The files say it better, see `outcome`.
        Written::Done | Written::Unknown => "it is not known what is in the file now.",
    };
    format!("{} ({path}): {why}", agent_name(agent))
}

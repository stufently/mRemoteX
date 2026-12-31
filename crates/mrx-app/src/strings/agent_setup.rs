//! The window that sets up the status of agents on a server.

use mrx_agent::hook::events::{self, Version};
use mrx_agent_setup::edit::{Refused, Setup, Warning};
use mrx_agent_setup::find::SetupProblem;
use mrx_agent_setup::{Goal, Installed};
use mrx_core::Agent;
use mrx_ssh::ExecError;

use super::agent_name;

pub const AGENT_STATUS: &str = "Agent status…";
pub const SETUP_TEXT: &str = "Agents inside tmux tell their status through entries in their own \
     settings on the server. Nothing changes there before you press the button below. Please do not \
     change these settings yourself meanwhile.";
pub const SETUP_GOAL: &str = "What to do";
pub const GOAL_SET_UP: &str = "Set up";
pub const GOAL_REMOVE: &str = "Remove";
pub const LOOKING_FOR_AGENTS: &str = "Looking for agents on the server…";
pub const WRITING_SETTINGS: &str = "Writing. Please wait for the end…";
pub const LOOK_AGAIN: &str = "Look again";
pub const NO_AGENTS: &str = "No agent was found on this server. If its settings are in a folder of \
     its own, type that folder below.";
pub const SETUP_CHANGES: &str = "What changes on the server";
pub const NOTHING_CHANGES: &str = "Nothing: all is done, or nothing is chosen.";
pub const OTHER_FOLDER: &str = "The settings are in another folder:";
pub const SETTINGS_FOLDER: &str = "Folder with the settings of the agent";
pub const FOLDER_HINT: &str = "~/.claude-work";
pub const LOOK_THERE: &str = "Look there";
pub const BAD_FOLDER: &str = "Type the whole path: it begins with / or with ~/.";
/// Of our script, as a person knows it.
pub const SCRIPT_PATH: &str = "~/.mremotex/agent-status.sh";
pub const CODEX_IN_BACKGROUND: &str = "Before tmux 3.9 only a Codex that was started with \
     --no-daemon has a status. One that shares a process in the background does not know its pane.";

/// `server` is safe to show.
pub fn agent_status_on(server: &str) -> String {
    format!("Agent status on {server}")
}

pub fn agents_found(count: usize) -> String {
    match count {
        1 => "1 agent found".to_owned(),
        count => format!("{count} agents found"),
    }
}

/// The button that writes.
pub fn setup_button(goal: Goal, files: usize) -> String {
    let goal = match goal {
        Goal::SetUp => GOAL_SET_UP,
        Goal::Remove => GOAL_REMOVE,
    };
    match files {
        0 => goal.to_owned(),
        1 => format!("{goal} (1 file)"),
        files => format!("{goal} ({files} files)"),
    }
}

pub fn setup_state(agent: Agent, state: Setup) -> String {
    let state = match state {
        Setup::NotSetUp => "not set up",
        Setup::SetUp => "set up",
        Setup::NeedsUpdate => "needs an update",
    };
    format!("{}: {state}", agent_name(agent))
}

pub fn setup_refused(agent: Agent) -> String {
    format!("{}: cannot be changed", agent_name(agent))
}

pub fn version(installed: Installed) -> String {
    let preview = if installed.is_preview {
        " (preview)"
    } else {
        ""
    };
    format!("{}{preview}", number(installed.version))
}

fn number(version: Version) -> String {
    let Version {
        major,
        minor,
        patch,
    } = version;
    format!("{major}.{minor}.{patch}")
}

/// The path is safe to show.
pub fn program(path: &str, version: &str) -> String {
    format!("{path}, version {version}")
}

/// They are safe to show.
pub fn setup_folders(folders: &[String]) -> String {
    match folders {
        [folder] => format!("Folder: {folder}"),
        folders => format!("Folders with the same file: {}", folders.join(", ")),
    }
}

/// The path is safe to show.
pub fn setup_file(path: &str) -> String {
    format!("File: {path}")
}

/// Why this file stays as it is. `has_program`: the agent itself was found.
pub fn why_refused(agent: Agent, refused: Refused, has_program: bool) -> String {
    match refused {
        Refused::TooOld => {
            let oldest = number(events::oldest(agent));
            return format!("This version is too old. Update the agent to {oldest} or newer.");
        }
        Refused::NoVersion if !has_program => "The program of this agent was not found.",
        Refused::NoVersion => "The agent did not say its version.",
        Refused::NotJson => "The file is not valid JSON. Correct it first.",
        Refused::Comments => "The file has comments where they would get lost.",
        Refused::TooLarge => "The file is larger than 1 MB.",
        Refused::UnknownShape if agent == Agent::OpenCode => {
            "The place of our plugin has a file that is not from this program."
        }
        Refused::UnknownShape => "The file has something else where the hooks of the agent are.",
        Refused::BrokenLink => "The path is a link that leads to nothing.",
        Refused::NotPlain => {
            "It is not an ordinary file that only you can change: it can be a folder, belong to \
             somebody else, have a second name, or be protected."
        }
        Refused::ForeignScript => {
            return format!("{SCRIPT_PATH} is not from this program, so it stays.");
        }
    }
    .to_owned()
}

/// The paths are safe to show.
pub fn shared_folder(folder: &str, other: &str, file: &str) -> String {
    format!(
        "{folder} is made of links into {other}, but has no link to {file}. Set up {other}, and \
         then make a link to its {file} in {folder} yourself. This program makes no links, and a \
         file of its own there could keep the agent from starting."
    )
}

pub fn setup_warning(agent: Agent, warning: Warning) -> &'static str {
    match warning {
        Warning::HooksOff if agent == Agent::Codex => {
            "Hooks are turned off in the config.toml of Codex. There is no status until you turn \
             them on."
        }
        Warning::HooksOff => {
            "Hooks are turned off in the settings (disableAllHooks). There is no status until you \
             turn them on."
        }
        Warning::OnlyManagedHooks => {
            "The administrator allows only managed hooks (allowManagedHooksOnly), so there is no \
             status."
        }
        Warning::TwoPlaces => {
            "The config.toml of Codex has hooks, too. Codex can warn about two places at each \
             start."
        }
        Warning::AsksAgain => {
            "Hooks of others come after ours in the file. Codex will ask you to confirm them \
             again."
        }
    }
}

pub fn setup_problem(problem: SetupProblem) -> String {
    match problem {
        SetupProblem::NotLinux => "This works only on servers with Linux.",
        SetupProblem::NoHome => "This user has no home folder on the server.",
        SetupProblem::NoTool(tool) => {
            return format!("The server has no program \"{tool}\", which is needed for this.");
        }
        SetupProblem::OldShell => "The shell /bin/sh of the server is too simple for this.",
        SetupProblem::NoAnswer => "The answer of the server makes no sense.",
    }
    .to_owned()
}

/// Of the search, which changes nothing.
pub fn search_failed(error: ExecError) -> &'static str {
    match error {
        ExecError::NoChannel => "No connection to this server can run the command.",
        ExecError::Timeout => "The server did not answer in time.",
        ExecError::TooLong => "The answer of the server is too long.",
        ExecError::Lost => "The connection was lost.",
    }
}

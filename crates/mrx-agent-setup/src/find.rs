//! Which agents a server has, and what is in their settings.

mod debug;
mod parts;
mod read;

use mrx_core::Agent;
use mrx_tmux::{Mark, Script, quote};
use zeroize::Zeroizing;

use crate::edit::Warning;
use crate::{Installed, PATHS};

pub use read::read;

/// The script itself keeps to less.
pub const MAX_ANSWER: usize = 5 * 1024 * 1024;

/// A folder with the settings of an agent, as a person has typed it.
#[derive(Clone, PartialEq, Eq)]
pub struct Place {
    pub agent: Agent,
    folder: String,
}

/// Why nothing can be set up on this server at all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetupProblem {
    /// Not Linux, or without `/proc`: a hook would not find its agent.
    NotLinux,
    /// The user has no folder.
    NoHome,
    /// This program is missing.
    NoTool(&'static str),
    /// The shell has no `printf` of its own.
    OldShell,
    /// The script did not run to its end.
    NoAnswer,
}

pub struct Found {
    /// None: it is not text, and then no folder in it is, either.
    home: Option<String>,
    pub script: ScriptFound,
    /// One for each folder with settings.
    pub agents: Vec<FoundAgent>,
}

/// `~/.mremotex/agent-status.sh`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScriptFound {
    Missing,
    /// The one of this program, or a newer one of another computer.
    Current,
    Old,
    /// Not from this program. It stays.
    Foreign,
}

pub struct FoundAgent {
    pub agent: Agent,
    /// The oldest one of those that were found.
    pub program: Option<Program>,
    pub folder: String,
    pub file: FileFound,
    pub warnings: Vec<Warning>,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Program {
    pub path: String,
    /// None: it did not say it.
    pub version: Option<Installed>,
}

pub struct FileFound {
    /// As the agent opens it.
    pub path: String,
    /// After all links. Two folders can have the same file.
    pub real: String,
    /// The last part of `path` itself is a link.
    pub is_link: bool,
    pub content: Content,
}

pub enum Content {
    Text(Zeroizing<Vec<u8>>),
    Missing,
    /// Missing in a folder where the rest are links into this other one of the same agent. A file
    /// here would not be what the person has meant, and can keep the agent from starting.
    Shared(String),
    TooLarge,
    BrokenLink,
    /// See `Refused::NotPlain`.
    NotPlain,
}

impl Place {
    /// None: it has to begin at the root or with `~/`, and to be one line.
    pub fn new(agent: Agent, folder: &str) -> Option<Self> {
        let is_whole = folder.starts_with('/') || folder.starts_with("~/");
        let is_line = !folder.chars().any(char::is_control);
        (is_whole && is_line).then(|| Self {
            agent,
            folder: folder.to_owned(),
        })
    }
}

impl Found {
    /// Whether this folder is what the server has made of the typed one.
    pub fn is_at(&self, place: &Place, folder: &str) -> bool {
        let whole = match (place.folder.strip_prefix('~'), &self.home) {
            (Some(rest), Some(home)) => format!("{home}{rest}"),
            (Some(_), None) => return false,
            (None, _) => place.folder.clone(),
        };
        whole.trim_end_matches('/') == folder
    }
}

impl FoundAgent {
    /// Before anything is known.
    fn new(agent: Agent) -> Self {
        let file = FileFound {
            path: String::new(),
            real: String::new(),
            is_link: false,
            content: Content::NotPlain,
        };
        Self {
            agent,
            program: None,
            folder: String::new(),
            file,
            warnings: Vec::new(),
        }
    }
}

/// Looks also into `typed`. The agents say their versions meanwhile, for which they have 5 s, and
/// Antigravity 15 s.
pub fn script(typed: &[Place], mark: &Mark) -> Script {
    let mut start = format!("n={}\ntyped() {{\n  :\n", mark.as_str());
    for place in typed {
        let (agent, folder) = (name(place.agent), quote::sh(&place.folder));
        start.push_str(&format!("  place {agent} {folder}\n"));
    }
    start.push_str("}\n");
    Script::plain(
        mark,
        &[
            &start,
            PATHS,
            include_str!("find/agents.sh"),
            include_str!("find/settings.sh"),
            "find_all",
        ],
    )
}

/// In the scripts of this crate.
pub(crate) fn name(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Antigravity => "antigravity",
        Agent::Qwen => "qwen",
        Agent::OpenCode => "opencode",
    }
}

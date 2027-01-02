//! What the window opens again and remembers, with its limits.

mod pins;
mod seen;

use std::collections::BTreeMap;

use crate::address::{is_control_or_break, normal_host};
use crate::tree::{MAX_TEXT_BYTES, NodeId};
pub use seen::SeenEnd;

/// Folders of one server.
const MAX_FOLDERS: usize = 10;
const MAX_ANSWERS: usize = 1000;
/// Characters. `mrx-tmux` reads no longer names.
const MAX_SESSION_NAME: usize = 256;

/// What the window opens again at the next start, and what it remembers of sessions.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct SessionState {
    pub tabs: Vec<SavedTab>,
    pub active: Option<usize>,
    /// Folders that are open in the tree.
    pub expanded: Vec<NodeId>,
    /// Folders on a server where sessions were created, the last one first.
    pub folders: BTreeMap<NodeId, Vec<String>>,
    /// Only those that are not the default.
    pub launch: BTreeMap<Agent, String>,
    /// Whether a server may write to the clipboard, the last answer at the end.
    pub clipboard: Vec<(Account, bool)>,
    /// The oldest one first.
    pub seen: Vec<SeenEnd>,
    /// The names of sessions that stand first under their server, the oldest pin first. A session
    /// that is made again with the same name is pinned, too.
    pub pinned: BTreeMap<NodeId, Vec<String>>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum SavedTab {
    Server(NodeId),
    /// A quick connection that is not in the tree.
    Address {
        host: String,
        port: u16,
        user: String,
    },
    /// The id of a local shell.
    Local(String),
    /// A session of tmux on a server of the tree.
    Tmux {
        server: NodeId,
        session: SavedSession,
    },
}

/// Which session it was. The numbers can be the same on another server, so the login counts, too.
#[derive(Clone, PartialEq, Eq)]
pub struct SavedSession {
    /// Of the server of tmux.
    pub pid: u32,
    /// Of the server of tmux, in seconds since 1970.
    pub start: u64,
    pub id: u32,
    pub created: u64,
    /// Only to be shown.
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
}

/// A login on a server. Two spellings of one address are equal, as for the keys of servers.
#[derive(Clone)]
pub struct Account {
    pub host: String,
    pub port: u16,
    pub user: String,
}

impl PartialEq for Account {
    fn eq(&self, other: &Self) -> bool {
        self.port == other.port
            && self.user == other.user
            && normal_host(&self.host) == normal_host(&other.host)
    }
}

impl Eq for Account {}

/// What a new session can start.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Agent {
    Claude,
    Codex,
    Antigravity,
    Qwen,
    OpenCode,
}

impl Agent {
    pub fn default_command(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "agy",
            Self::Qwen => "qwen",
            Self::OpenCode => "opencode",
        }
    }
}

impl SessionState {
    /// A path that is empty or too long is not remembered.
    pub fn remember_folder(&mut self, server: NodeId, path: String) {
        if !is_folder(&path) {
            return;
        }
        let paths = self.folders.entry(server).or_default();
        paths.retain(|other| *other != path);
        paths.insert(0, path);
        paths.truncate(MAX_FOLDERS);
    }

    pub fn launch_command(&self, agent: Agent) -> &str {
        let changed = self.launch.get(&agent);
        changed.map_or(agent.default_command(), String::as_str)
    }

    /// None: the default again. A command that is empty, too long or not one line changes nothing.
    pub fn set_launch(&mut self, agent: Agent, command: Option<String>) {
        match command {
            Some(command) if !is_command(&command) => {}
            Some(command) if command != agent.default_command() => {
                self.launch.insert(agent, command);
            }
            _ => {
                self.launch.remove(&agent);
            }
        }
    }

    /// None: nobody has answered yet.
    pub fn clipboard_answer(&self, account: &Account) -> Option<bool> {
        let mut answers = self.clipboard.iter().rev();
        let (_, allow) = answers.find(|(other, _)| other == account)?;
        Some(*allow)
    }

    /// None: to be asked again.
    pub fn set_clipboard(&mut self, account: Account, allow: Option<bool>) {
        self.clipboard.retain(|(other, _)| *other != account);
        self.clipboard.extend(allow.map(|allow| (account, allow)));
        self.drop_old_answers();
    }

    /// Keeps to the limits, also for what comes from a file. A name is cut. A folder or a command
    /// goes as a whole: a part of it would mean something else. Twice is the same as once, or a
    /// vault that is read back would differ from what was written.
    pub fn tidy(&mut self) {
        for tab in &mut self.tabs {
            if let SavedTab::Tmux { session, .. } = tab
                && let Some((end, _)) = session.name.char_indices().nth(MAX_SESSION_NAME)
            {
                session.name.truncate(end);
            }
        }
        self.folders.retain(|_, paths| {
            paths.retain(|path| is_folder(path));
            paths.truncate(MAX_FOLDERS);
            !paths.is_empty()
        });
        self.launch
            .retain(|agent, command| is_command(command) && command != agent.default_command());
        self.drop_old_answers();
        seen::tidy(&mut self.seen);
        pins::tidy(&mut self.pinned);
    }

    fn drop_old_answers(&mut self) {
        let old = self.clipboard.len().saturating_sub(MAX_ANSWERS);
        self.clipboard.drain(..old);
    }
}

fn is_folder(path: &str) -> bool {
    !path.is_empty() && path.len() <= MAX_TEXT_BYTES
}

fn is_command(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_TEXT_BYTES && !text.contains(is_control_or_break)
}

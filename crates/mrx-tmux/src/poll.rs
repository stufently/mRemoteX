//! Which sessions there are, and what the agents in their panes do.

mod panes;
mod read;
mod script;
mod status;

use std::fmt;

use mrx_agent::Raw;
use mrx_core::Agent;

use crate::{SessionKey, Version};
pub(crate) use panes::key;
pub use read::read;
pub use script::script;

/// A name is only for the screen, so it is cut: a server may have one of any length.
const MAX_NAME: usize = 256;

#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub version: Version,
    /// The oldest first.
    pub sessions: Vec<Session>,
    /// None: not known.
    pub clients: Option<Vec<ClientFound>>,
    /// Whether tmux ends with its last client. None: not known, as without a server.
    pub exit_unattached: Option<bool>,
    /// Seconds since 1970, by the clock of the server. 0: it does not say.
    pub server_now: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    pub key: SessionKey,
    /// At most 256 characters, any of them.
    pub name: String,
    /// How many clients show it.
    pub attached: u32,
    pub windows: u32,
    /// Whether the session can end when its last client goes.
    pub destroy_unattached: bool,
    /// Each one once. All sessions of a group have the same panes.
    pub panes: Vec<PaneFound>,
}

/// The numbers are without the "@" and "%" that tmux writes before them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaneFound {
    pub window: u32,
    pub pane: u32,
    /// The same for a person.
    pub place: Place,
    /// The one whose report this is, or the one in the foreground.
    pub agent: Option<Agent>,
    /// The process of a hook that says this was alive, and in this very pane.
    pub raw: Option<Raw>,
}

/// A pane as tmux shows it to a person. Its numbers can change while the pane lives, and a session of
/// the same group can have others.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Place {
    pub window: u32,
    pub pane: u32,
    /// Of the window. At most 256 characters, any of them.
    pub name: String,
}

/// A client and what it shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClientFound {
    pub pid: u32,
    pub session: u32,
    pub window: u32,
    pub pane: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PollProblem {
    NoTmux,
    /// Older than 3.0.
    TooOld,
    /// The user may not speak to this tmux.
    NotAllowed,
    /// Not a whole answer, or an error that this program does not know.
    Garbled,
}

/// Without the names of the sessions.
impl fmt::Debug for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Found ({} sessions)", self.sessions.len())
    }
}

impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Place ({}, {})", self.window, self.pane)
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Session ({:?})", self.key)
    }
}

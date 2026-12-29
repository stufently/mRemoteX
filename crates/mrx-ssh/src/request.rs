//! What to connect to and how.

use std::fmt;
use std::time::Duration;

use crate::auth::AuthMethod;

/// Size of the terminal in cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PtySize {
    pub cols: u16,
    pub rows: u16,
}

impl PtySize {
    /// Columns and rows for the server. Zero would mean "unknown".
    pub(crate) fn at_least_one(self) -> (u32, u32) {
        (self.cols.max(1).into(), self.rows.max(1).into())
    }
}

/// How long each phase may take. `auth` includes the start of the shell, and is the limit for
/// the start of every later program. The time a
/// human needs for a question does not count.
#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    pub tcp: Duration,
    pub handshake: Duration,
    /// For the disk, which may not answer: reading one key file, or saving a host key
    /// the user has agreed to.
    pub save: Duration,
    pub auth: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        let limit = Duration::from_secs(15);
        Self {
            tcp: limit,
            handshake: limit,
            save: limit,
            auth: limit,
        }
    }
}

pub struct ConnectRequest {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: AuthMethod,
    pub size: PtySize,
    pub timeouts: Timeouts,
    /// After this silence the server is asked for a sign of life. It is given up after
    /// four of these times without a byte from it. `None`: never.
    pub keepalive: Option<Duration>,
    pub begin: Begin,
}

/// What follows the login.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Begin {
    /// A shell in the terminal. The session ends with it.
    Shell,
    /// Nothing until `SessionHandle::start`. The connection outlives its programs.
    Wait,
}

/// What runs in the terminal.
#[derive(Clone, PartialEq, Eq)]
pub enum Program {
    /// The login shell of the user.
    Shell,
    /// The same, but the session ends with it, as with `Begin::Shell`.
    LastShell,
    /// The login shell runs this line.
    Command(String),
}

/// Without the command: it can have names that are nobody's business.
impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Shell => "Shell",
            Self::LastShell => "LastShell",
            Self::Command(_) => "Command",
        })
    }
}

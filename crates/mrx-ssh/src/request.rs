//! What to connect to and how.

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

/// How long each phase may take. `auth` includes the start of the shell. The time a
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
}

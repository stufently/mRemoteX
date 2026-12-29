//! What goes with a session that ends.

use mrx_core::NodeId;
use mrx_tmux::SessionKey;

use super::server::Server;
use super::{Sessions, known_sessions};

/// As far as the server has told.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AtStake {
    pub windows: u32,
    /// Clients of others.
    pub others: u32,
}

impl AtStake {
    pub fn is_within(self, shown: Self) -> bool {
        self.windows <= shown.windows && self.others <= shown.others
    }
}

impl Server {
    /// By the last answer, also of a connection that is lost. None: the session was not in it.
    pub fn at_stake(&self, key: &SessionKey) -> Option<AtStake> {
        let rows = self.watch.state();
        let known = known_sessions(&rows);
        let session = known.iter().find(|session| session.key == *key)?;
        Some(AtStake {
            windows: session.windows,
            others: self.others.get(key).copied().unwrap_or(0),
        })
    }
}

impl Sessions {
    pub fn at_stake(&self, server: NodeId, key: &SessionKey) -> Option<AtStake> {
        self.servers.get(&server)?.at_stake(key)
    }
}

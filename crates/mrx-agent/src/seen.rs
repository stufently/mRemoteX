//! Which finished turns a person has seen.

use std::collections::VecDeque;

use mrx_core::NodeId;

use crate::Stamp;

const MAX_SEEN: usize = 1000;

/// A pane of tmux. The numbers of tmux begin anew with its server, so that counts, too.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PaneId {
    pub server: NodeId,
    /// Of the server of tmux.
    pub server_pid: u32,
    /// Of the server of tmux, in seconds since 1970.
    pub server_start: u64,
    pub pane: u32,
}

/// The last seen end of each pane, so that it does not come back after a restart.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Seen(VecDeque<(PaneId, Stamp)>);

impl Seen {
    /// Takes the place of what was seen in this pane before. The oldest of too many is forgotten.
    pub fn remember(&mut self, pane: PaneId, stamp: Stamp) {
        self.0.retain(|(other, _)| *other != pane);
        self.0.push_back((pane, stamp));
        if self.0.len() > MAX_SEEN {
            self.0.pop_front();
        }
    }

    /// Exactly this end. A newer or an older one was not seen: the clock of a server can go back.
    pub fn has(&self, pane: &PaneId, stamp: &Stamp) -> bool {
        self.iter()
            .any(|(other, seen)| other == pane && seen == stamp)
    }

    /// Forgets the panes of all other servers.
    pub fn retain_servers(&mut self, is_known: impl Fn(NodeId) -> bool) {
        self.0.retain(|(pane, _)| is_known(pane.server));
    }

    /// The oldest one first: `remember` in this order gives the same again.
    pub fn iter(&self) -> impl Iterator<Item = &(PaneId, Stamp)> {
        self.0.iter()
    }
}

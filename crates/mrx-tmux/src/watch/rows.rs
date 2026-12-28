//! What the tree shows under a server.

use std::mem;

use crate::poll::Session;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Rows {
    None,
    Live(Vec<Session>),
    /// The last known sessions of a server that does not answer.
    NoData(Vec<Session>),
    /// The last known sessions of a server without a connection.
    Disconnected(Vec<Session>),
}

impl Rows {
    pub(super) fn lose_data(&mut self) {
        *self = Self::NoData(self.take());
    }

    pub(super) fn disconnect(&mut self) {
        let sessions = self.take();
        if !sessions.is_empty() {
            *self = Self::Disconnected(sessions);
        }
    }

    fn take(&mut self) -> Vec<Session> {
        match mem::replace(self, Self::None) {
            Self::None => Vec::new(),
            Self::Live(sessions) | Self::NoData(sessions) | Self::Disconnected(sessions) => {
                sessions
            }
        }
    }
}

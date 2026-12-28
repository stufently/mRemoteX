//! The output of the client of tmux.

use std::sync::Arc;

use mrx_ssh::{SessionEvent, SessionSink};
use mrx_tmux::Mark;

use crate::load_test::CountingSink;

/// What the thread of a connection and its tab share about the client.
#[derive(Default)]
pub struct Client;

impl Client {
    /// Call it before the client starts. Its output begins with a line that has this mark.
    pub fn expect(&self, _: &Mark) {}

    /// The process on the server. None: there is none, or it has not said it.
    pub fn pid(&self) -> Option<u32> {
        None
    }

    /// Nothing that still comes is for the screen.
    pub fn leave(&self) {}
}

pub struct ClientSink {
    pub inner: CountingSink<SessionEvent>,
    pub client: Arc<Client>,
}

impl SessionSink for ClientSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.inner.on_output(bytes)
    }

    fn on_event(&mut self, event: SessionEvent) {
        self.inner.on_event(event);
    }
}

#[cfg(test)]
mod tests;

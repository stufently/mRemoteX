//! The output of the client of tmux.

use std::sync::Arc;

use mrx_ssh::{SessionEvent, SessionSink};
use mrx_tmux::Mark;
use mrx_tmux::attach::FirstLine;
use parking_lot::Mutex;

use crate::load_test::CountingSink;

/// What the thread of a connection and its tab share about the client.
#[derive(Default)]
pub struct Client(Mutex<State>);

#[derive(Default)]
struct State {
    /// Until the line has come that is not for the screen.
    first: Option<FirstLine>,
    pid: Option<u32>,
    left: bool,
}

impl Client {
    /// Call it before the client starts. Its output begins with a line that has this mark.
    pub fn expect(&self, mark: &Mark) {
        let mut state = self.0.lock();
        (state.first, state.pid) = (Some(FirstLine::new(mark)), None);
    }

    /// The process on the server. None: there is none, or it has not said it.
    pub fn pid(&self) -> Option<u32> {
        self.0.lock().pid
    }

    /// As if the first line had come.
    #[cfg(test)]
    pub fn runs_as(&self, pid: u32) {
        let mut state = self.0.lock();
        (state.first, state.pid) = (None, Some(pid));
    }

    /// Nothing that still comes is for the screen.
    pub fn leave(&self) {
        *self.0.lock() = State {
            left: true,
            ..State::default()
        };
    }
}

pub struct ClientSink {
    pub inner: CountingSink<SessionEvent>,
    pub client: Arc<Client>,
}

impl SessionSink for ClientSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        // Held until the terminal has the output, or it could come after `leave`.
        let mut state = self.client.0.lock();
        if state.left {
            return Vec::new();
        }
        let Some(first) = &mut state.first else {
            return self.inner.on_output(bytes);
        };
        let Some((pid, rest)) = first.feed(bytes) else {
            return Vec::new();
        };
        (state.first, state.pid) = (None, pid);
        self.inner.on_output(&rest)
    }

    fn on_event(&mut self, event: SessionEvent) {
        if let SessionEvent::Exited { .. } | SessionEvent::Closed { .. } | SessionEvent::Failed(_) =
            &event
        {
            let mut state = self.client.0.lock();
            state.pid = None;
            if let Some(first) = state.first.take() {
                // There is no client, and this says why. Nobody waits for a reply.
                self.inner.on_output(&first.into_held());
            }
        }
        self.inner.on_event(event);
    }
}

#[cfg(test)]
mod tests;

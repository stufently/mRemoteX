//! The way of a session into its terminal and to the window.

use std::sync::Arc;

use mrx_local::{LocalEnd, LocalSink};
use mrx_ssh::{SessionEvent, SessionSink};
use tokio::sync::mpsc;

use super::SharedTerminal;

/// Parses the output of a session into a `SharedTerminal` and passes its events, `E`, to the
/// window. It never waits for the window, only for the model: a local shell cannot be closed
/// while the sink is busy.
pub struct ViewSink<E> {
    shared: Arc<SharedTerminal>,
    events: mpsc::UnboundedSender<E>,
}

impl<E> ViewSink<E> {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new(shared: Arc<SharedTerminal>) -> (Self, mpsc::UnboundedReceiver<E>) {
        let (events, receiver) = mpsc::unbounded_channel();
        (Self { shared, events }, receiver)
    }
}

impl LocalSink for ViewSink<LocalEnd> {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.shared.feed(bytes)
    }

    fn on_end(&mut self, end: LocalEnd) {
        let _ = self.events.send(end);
    }
}

impl SessionSink for ViewSink<SessionEvent> {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.shared.feed(bytes)
    }

    fn on_event(&mut self, event: SessionEvent) {
        // Without a receiver the tab is closed, and nobody needs the event.
        let _ = self.events.send(event);
    }
}

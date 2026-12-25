//! The terminal that a session and the window share.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mrx_ssh::{SessionEvent, SessionSink};
use mrx_term::TerminalModel;
use parking_lot::Mutex;
use tokio::sync::mpsc;

/// A terminal that the session writes to and the window draws.
pub struct SharedTerminal {
    /// The mutex is from `parking_lot` because it is fair from time to time. Under
    /// a flood the session takes the lock again at once, and with the one from std
    /// the window hardly ever gets it.
    pub model: Mutex<TerminalModel>,
    /// The model has changed since the window last looked at it.
    pub dirty: AtomicBool,
}

impl SharedTerminal {
    pub fn new(model: TerminalModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            dirty: AtomicBool::new(false),
        })
    }
}

/// Parses the output of a session into a `SharedTerminal` and passes its events
/// to the window.
pub struct ViewSink {
    shared: Arc<SharedTerminal>,
    events: mpsc::UnboundedSender<SessionEvent>,
}

impl ViewSink {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new(shared: Arc<SharedTerminal>) -> (Self, mpsc::UnboundedReceiver<SessionEvent>) {
        let (events, receiver) = mpsc::unbounded_channel();
        (Self { shared, events }, receiver)
    }
}

impl SessionSink for ViewSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut model = self.shared.model.lock();
        let reply = model.feed(bytes);
        self.shared.dirty.store(true, Ordering::Release);
        reply
    }

    fn on_event(&mut self, event: SessionEvent) {
        // Without a receiver the tab is closed, and nobody needs the event.
        let _ = self.events.send(event);
    }
}

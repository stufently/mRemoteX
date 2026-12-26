//! The terminal that a session and the window share.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mrx_ssh::{SessionEvent, SessionSink};
use mrx_term::TerminalModel;
use parking_lot::Mutex;
use tokio::sync::mpsc;

/// In this order: the end of an unfinished sequence and of a frame that is held back; the main
/// screen; no events of the mouse, plain paste and cursor keys; the cursor visible, lines that
/// wrap, no insert mode; the whole screen scrolls, with the cursor left where it is; no colors
/// and no line drawing. A full reset would erase the scrollback.
const PROGRAM_IS_GONE: &[u8] = b"\x18\x1b[?2026l\x18\x1b[?1049l\
    \x1b[?1000;1002;1003;1004;1005;1006;2004;1l\x1b>\x1b[?25;7h\x1b[4l\
    \x1b7\x1b[?6l\x1b[r\x1b8\x1b[0m\x0f\x1b(B";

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

    /// A line of the window itself, under everything that the session has written. Whatever
    /// the last program has switched on is off after it; the scrollback stays.
    pub fn write_line(&self, line: &str) {
        let mut model = self.model.lock();
        model.feed(PROGRAM_IS_GONE);
        if model.cursor_column() > 0 {
            model.feed(b"\r\n");
        }
        model.feed(line.as_bytes());
        drop(model);
        self.dirty.store(true, Ordering::Release);
    }

    /// Before a new session writes under the line of the window.
    pub fn new_line(&self) {
        let mut model = self.model.lock();
        if model.cursor_column() > 0 {
            model.feed(b"\r\n");
        }
        drop(model);
        self.dirty.store(true, Ordering::Release);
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

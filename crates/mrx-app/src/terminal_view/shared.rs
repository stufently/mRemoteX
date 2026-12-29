//! The terminal that a session and the window share.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mrx_local::{LocalEnd, LocalSink};
use mrx_ssh::{SessionEvent, SessionSink};
use mrx_term::TerminalModel;
use parking_lot::Mutex;
use tokio::sync::mpsc;

use super::copies::Copies;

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
    pub copies: Copies,
    /// A session has written since the last `new_screen`.
    written: AtomicBool,
}

impl SharedTerminal {
    pub fn new(model: TerminalModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            dirty: AtomicBool::new(false),
            copies: Copies::default(),
            written: AtomicBool::new(false),
        })
    }

    /// What a session writes. Gives the answer of the terminal.
    pub fn feed(&self, bytes: &[u8]) -> Vec<u8> {
        let mut model = self.model.lock();
        let reply = model.feed(bytes);
        if let Some(copied) = model.take_copied() {
            self.copies.add(copied);
        }
        self.written.store(true, Ordering::Relaxed);
        self.dirty.store(true, Ordering::Release);
        reply
    }

    /// A line of the window itself, under everything that the session has written. Whatever
    /// the last program has switched on is off after it; the scrollback stays.
    pub fn write_line(&self, line: &str) {
        let mut model = self.model.lock();
        model.feed(PROGRAM_IS_GONE);
        to_free_line(&mut model);
        model.feed(line.as_bytes());
        drop(model);
        self.dirty.store(true, Ordering::Release);
    }

    /// Before a program that believes that the screen is empty and writes to places on it: the
    /// console of a local shell, or tmux. What is there goes into the scrollback, but not when
    /// only the window has written: a tab can try to connect all night.
    pub fn new_screen(&self) {
        let mut model = self.model.lock();
        model.feed(PROGRAM_IS_GONE);
        if self.written.swap(false, Ordering::Relaxed) {
            model.feed(b"\x1b[2J\x1b[H");
            begin(&mut model);
        } else {
            // Somebody can be reading what was there before.
            model.feed(b"\x1b[H\x1b[J");
            model.forget_title();
        }
        drop(model);
        self.dirty.store(true, Ordering::Release);
    }

    /// Before a new session writes under the line of the window.
    pub fn new_line(&self) {
        let mut model = self.model.lock();
        to_free_line(&mut model);
        begin(&mut model);
        drop(model);
        self.dirty.store(true, Ordering::Release);
    }
}

/// The cursor can be at the start of a line with text: after a progress bar, for example.
fn to_free_line(model: &mut TerminalModel) {
    if model.is_line_used() {
        model.feed(b"\r\n");
    }
}

/// The title is of the last session, and so is the place that somebody has scrolled to.
fn begin(model: &mut TerminalModel) {
    model.forget_title();
    model.scroll_to_bottom();
}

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

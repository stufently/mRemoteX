//! The terminal that a session and the window share.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mrx_local::{LocalEnd, LocalSink};
use mrx_ssh::{SessionEvent, SessionSink};
use mrx_term::{GridSize, TerminalModel};
use parking_lot::Mutex;
use tokio::sync::mpsc;

use super::copies::Copies;
use super::picture::Picture;

/// The end of an unfinished sequence and of a frame that is held back.
const FRAME_ENDS: &[u8] = b"\x18\x1b[?2026l\x18";
const MAIN_SCREEN: &[u8] = b"\x1b[?1049l";
/// In this order: no events of the mouse, plain paste and cursor keys; the cursor visible, lines
/// that wrap, no insert mode; the whole screen scrolls, with the cursor left where it is; no
/// colors and no line drawing. A full reset would erase the scrollback.
const NO_MODES: &[u8] = b"\x1b[?1000;1002;1003;1004;1005;1006;2004;1l\x1b>\x1b[?25;7h\x1b[4l\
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
    /// Until a session writes again. Always locked after the model.
    picture: Mutex<Option<Picture>>,
}

impl SharedTerminal {
    pub fn new(model: TerminalModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            dirty: AtomicBool::new(false),
            copies: Copies::default(),
            written: AtomicBool::new(false),
            picture: Mutex::default(),
        })
    }

    /// What a session writes. Gives the answer of the terminal.
    pub fn feed(&self, bytes: &[u8]) -> Vec<u8> {
        let mut model = self.model.lock();
        if !bytes.is_empty() && self.picture.lock().take().is_some() {
            self.clear(&mut model);
        }
        let reply = model.feed(bytes);
        if let Some(copied) = model.take_copied() {
            self.copies.add(copied);
        }
        self.written.store(true, Ordering::Relaxed);
        self.dirty.store(true, Ordering::Release);
        reply
    }

    /// The connection is lost. What the program has drawn on the whole screen stays in view until
    /// a session writes again.
    pub fn keep_picture(&self) {
        let mut model = self.model.lock();
        let mut picture = self.picture.lock();
        if model.is_alternate() && picture.is_none() {
            model.feed(FRAME_ENDS);
            model.feed(NO_MODES);
            *picture = Some(Picture::keep(&mut model));
        }
    }

    pub fn resize(&self, size: GridSize) {
        let mut model = self.model.lock();
        match &*self.picture.lock() {
            Some(picture) => picture.resize(&mut model, size),
            None => model.resize(size),
        }
    }

    /// A line of the window itself, under everything that the session has written. Whatever
    /// the last program has switched on is off after it; the scrollback stays.
    pub fn write_line(&self, line: &str) {
        let mut model = self.model.lock();
        if let Some(picture) = &mut *self.picture.lock() {
            picture.write_line(&mut model, line);
        } else {
            program_is_gone(&mut model);
            to_free_line(&mut model);
            model.feed(line.as_bytes());
        }
        drop(model);
        self.dirty.store(true, Ordering::Release);
    }

    /// Before a program that believes that the screen is empty and writes to places on it: the
    /// console of a local shell, or tmux. What is there goes into the scrollback, but not when
    /// only the window has written: a tab can try to connect all night. A picture that is kept
    /// stays until the program writes.
    pub fn new_screen(&self) {
        let mut model = self.model.lock();
        match self.picture.lock().is_some() {
            true => model.forget_title(),
            false => self.clear(&mut model),
        }
        drop(model);
        self.dirty.store(true, Ordering::Release);
    }

    fn clear(&self, model: &mut TerminalModel) {
        program_is_gone(model);
        if self.written.swap(false, Ordering::Relaxed) {
            model.feed(b"\x1b[2J\x1b[H");
            begin(model);
        } else {
            // Somebody can be reading what was there before.
            model.feed(b"\x1b[H\x1b[J");
            model.forget_title();
        }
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

fn program_is_gone(model: &mut TerminalModel) {
    for part in [FRAME_ENDS, MAIN_SCREEN, NO_MODES] {
        model.feed(part);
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

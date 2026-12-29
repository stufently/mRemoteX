//! What the server of a terminal wants on the clipboard.

use mrx_term::Copied;
use parking_lot::Mutex;

/// Text counts only while somebody looks at the terminal: a server in the background must not
/// change the clipboard, not even later. Of all others nothing is kept.
#[derive(Default)]
pub struct Copies(Mutex<State>);

#[derive(Default)]
struct State {
    is_watched: bool,
    /// Only the last one.
    copied: Option<Copied>,
}

impl Copies {
    /// Whether the terminal is on the screen, in the window that is in use. Gives whether that has
    /// just begun.
    pub fn watch(&self, is_watched: bool) -> bool {
        let mut state = self.0.lock();
        if !is_watched {
            state.copied = None;
        }
        !std::mem::replace(&mut state.is_watched, is_watched) && is_watched
    }

    /// From the thread of the session.
    pub(super) fn add(&self, copied: Copied) {
        let mut state = self.0.lock();
        if state.is_watched {
            state.copied = Some(copied);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.lock().copied.is_none()
    }

    pub fn take(&self) -> Option<Copied> {
        self.0.lock().copied.take()
    }
}

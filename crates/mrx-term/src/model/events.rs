//! What the terminal library reports while it parses.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::vte::ansi::{Rgb as VteRgb, Timeout};

/// Most replies returned by one `feed`. No reply is longer than a few dozen
/// bytes, so this also limits the size. The rest is dropped.
const MAX_REPLIES: usize = 1024;

type ColorFormatter = Arc<dyn Fn(VteRgb) -> String + Sync + Send>;

pub(super) enum Reply {
    Text(String),
    /// The color is looked up after parsing: the listener cannot reach `Term`.
    Color(usize, ColorFormatter),
}

/// What the terminal reported while parsing one chunk.
#[derive(Default)]
pub(super) struct Events {
    pub(super) replies: Vec<Reply>,
    /// `Some(None)` means the title was reset.
    pub(super) title: Option<Option<String>>,
    #[cfg(test)]
    pub(super) log: Vec<Event>,
}

impl Events {
    pub(super) fn reply(&mut self, reply: Reply) {
        if self.replies.len() < MAX_REPLIES {
            self.replies.push(reply);
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Listener(Arc<Mutex<Events>>);

impl Listener {
    pub(super) fn events(&self) -> MutexGuard<'_, Events> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let mut events = self.events();
        #[cfg(test)]
        events.log.push(event.clone());
        let reply = match event {
            Event::PtyWrite(text) => Reply::Text(text),
            Event::ColorRequest(index, format) => Reply::Color(index, format),
            Event::Title(title) => {
                events.title = Some(Some(title));
                return;
            }
            Event::ResetTitle => {
                events.title = Some(None);
                return;
            }
            _ => return,
        };
        events.reply(reply);
    }
}

/// Turns off buffering of synchronized updates. The parser would hold the output
/// back until the server ends the update, and the last bytes before a
/// disconnect could stay invisible.
#[derive(Default)]
pub(super) struct NoSyncBuffering;

impl Timeout for NoSyncBuffering {
    fn set_timeout(&mut self, _: Duration) {}

    fn clear_timeout(&mut self) {}

    fn pending_timeout(&self) -> bool {
        false
    }
}

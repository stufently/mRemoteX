//! The second click of a double click must not agree to something that has just appeared under
//! the pointer.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::Cancel;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, KeyBinding, NoAction, Subscription, Window, div};

const KEY_CONTEXT: &str = "Typing";

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // An action does not tell a press from a key that is held, so `guard` and `with_enter` take
    // the key.
    cx.bind_keys([
        KeyBinding::new("escape", NoAction, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", NoAction, Some("Typing > Input")),
    ]);
}

const TOO_FAST: Duration = Duration::from_millis(500);

/// When something has appeared.
#[derive(Clone, Copy)]
pub struct Shown(Instant);

impl Shown {
    pub fn now() -> Self {
        Self(now())
    }

    pub fn is_too_fresh(self) -> bool {
        now().duration_since(self.0) < TOO_FAST
    }
}

/// The same for a question that can come while somebody types for the terminal: each key without a
/// pause before it begins the time anew. Tab and Enter could press any button.
pub struct Typing {
    last: Rc<Cell<Shown>>,
    /// The key that is down went down too early. A button acts only when it comes up, perhaps much
    /// later.
    is_old: Rc<Cell<bool>>,
    /// None: the user has just asked for the question, so only its first moment counts.
    keys: Option<Subscription>,
}

impl Typing {
    /// Call it when the question appears.
    pub fn watch(window: &Window, cx: &mut App) -> Rc<Self> {
        Self::new(false, window, cx)
    }

    /// The same for a question that comes by itself: until somebody makes a pause, no key does
    /// anything, not even "no".
    pub fn unexpected(window: &Window, cx: &mut App) -> Rc<Self> {
        Self::new(true, window, cx)
    }

    fn new(is_unexpected: bool, window: &Window, cx: &mut App) -> Rc<Self> {
        let last = Rc::new(Cell::new(Shown::now()));
        let is_old = Rc::new(Cell::new(true));
        let (time, old) = (last.clone(), is_old.clone());
        let shown_in = window.window_handle();
        let keys = cx.intercept_keystrokes(move |_, window, cx| {
            // A dialog that is closed can still fade away.
            let is_here = window.window_handle() == shown_in && window.has_active_dialog(cx);
            if is_here && go_on(&time) && is_unexpected {
                old.set(true);
                cx.stop_propagation();
            }
        });
        Rc::new(Self {
            last,
            is_old,
            keys: Some(keys),
        })
    }

    /// For a question that the user expects.
    pub fn expected() -> Rc<Self> {
        let last = Rc::new(Cell::new(Shown::now()));
        Rc::new(Self {
            last,
            is_old: Rc::default(),
            keys: None,
        })
    }

    /// Goes around what somebody could press by accident. A key counts there only if it goes down
    /// after the first moment, and not if it is held since before.
    pub fn guard(self: &Rc<Self>, content: impl IntoElement) -> Div {
        let typing = self.clone();
        div()
            .key_context(KEY_CONTEXT)
            .capture_key_down(move |event, window, cx| {
                if !event.is_held {
                    let is_old = typing.keys.is_some() && typing.is_too_fresh();
                    typing.is_old.set(is_old);
                }
                let is_escape = event.keystroke.key == "escape";
                let is_old = typing.is_old.get();
                if is_old || is_escape {
                    window.prevent_default();
                    cx.stop_propagation();
                }
                if is_escape && !is_old && !event.is_held {
                    window.dispatch_action(Box::new(Cancel), cx);
                }
            })
            .child(content)
    }

    /// Text can come without a key, from an input method. Gives whether it was meant for something
    /// else.
    pub fn text(&self) -> bool {
        self.keys.is_some() && go_on(&self.last)
    }

    pub fn is_too_fresh(&self) -> bool {
        self.last.get().is_too_fresh()
    }
}

fn go_on(last: &Cell<Shown>) -> bool {
    let goes_on = last.get().is_too_fresh();
    if goes_on {
        last.set(Shown::now());
    }
    goes_on
}

#[cfg(not(test))]
fn now() -> Instant {
    Instant::now()
}

#[cfg(test)]
use tests::now;
#[cfg(test)]
pub use tests::{let_pass, let_time_pass};

/// In a test this time stands still, so a slow computer changes nothing.
#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static NOW: Cell<Instant> = Cell::new(Instant::now());
    }

    pub fn now() -> Instant {
        NOW.get()
    }

    /// Enough for the next click to count.
    pub fn let_time_pass() {
        let_pass(TOO_FAST);
    }

    pub fn let_pass(time: Duration) {
        NOW.set(now() + time);
    }
}

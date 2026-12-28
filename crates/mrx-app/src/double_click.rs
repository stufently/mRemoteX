//! The second click of a double click must not agree to something that has just appeared under
//! the pointer.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{App, Subscription};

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
    /// None: the user has just asked for the question, so only its first moment counts.
    keys: Option<Subscription>,
}

impl Typing {
    /// Call it when the question appears.
    pub fn watch(cx: &mut App) -> Rc<Self> {
        let last = Rc::new(Cell::new(Shown::now()));
        let time = last.clone();
        let keys = cx.intercept_keystrokes(move |_, _, _| {
            go_on(&time);
        });
        Rc::new(Self {
            last,
            keys: Some(keys),
        })
    }

    /// For a question that the user expects.
    pub fn expected() -> Rc<Self> {
        let last = Rc::new(Cell::new(Shown::now()));
        Rc::new(Self { last, keys: None })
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

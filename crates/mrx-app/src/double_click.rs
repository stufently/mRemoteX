//! The second click of a double click must not agree to something that has just appeared under
//! the pointer.

mod typing;

use std::time::{Duration, Instant};

pub use typing::{Guarded, Typing, init};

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
    use std::cell::Cell;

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

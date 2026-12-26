//! The second click of a double click must not agree to something that has just appeared under
//! the pointer.

use std::time::{Duration, Instant};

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
pub use tests::let_time_pass;
#[cfg(test)]
use tests::now;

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
        NOW.set(now() + TOO_FAST);
    }
}

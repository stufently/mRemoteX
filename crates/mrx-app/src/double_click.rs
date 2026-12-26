//! The second click of a double click must not agree to something that has just appeared under
//! the pointer.

use std::time::{Duration, Instant};

pub const TOO_FAST: Duration = Duration::from_millis(500);

/// When something has appeared.
#[derive(Clone, Copy)]
pub struct Shown(Instant);

impl Shown {
    pub fn now() -> Self {
        Self(Instant::now())
    }

    pub fn is_too_fresh(self) -> bool {
        self.0.elapsed() < TOO_FAST
    }
}

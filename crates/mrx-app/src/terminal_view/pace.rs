//! How often the terminal is drawn.

use std::time::{Duration, Instant};

/// Limits redraws to 60 per second, also on a faster display.
#[derive(Default)]
pub(super) struct Pace {
    due: Option<Instant>,
}

impl Pace {
    pub(super) const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
    /// Frames of a 60 Hz display do not come at exact times. The average rate
    /// stays right: `due` never moves by less than `FRAME`.
    const EARLY: Duration = Duration::from_millis(2);

    pub(super) fn ready(&mut self, now: Instant) -> bool {
        let due = self.due.unwrap_or(now);
        if now + Self::EARLY < due {
            return false;
        }
        self.due = Some(due.max(now) + Self::FRAME);
        true
    }
}

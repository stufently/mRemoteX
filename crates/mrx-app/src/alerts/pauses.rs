//! How often one place can have an alert. A server can send as much as it wants.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// One tab shows no more than one message in this time, and one agent no more than one end. A
/// question has to last longer than that anyway.
const PAUSE: Duration = Duration::from_secs(5);

/// When the pause of each place is over.
pub(super) struct Pauses<Place>(BTreeMap<Place, Instant>);

impl<Place> Default for Pauses<Place> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<Place: Ord> Pauses<Place> {
    /// Call it before the others.
    pub fn forget_old(&mut self, now: Instant) {
        self.0.retain(|_, end| *end > now);
    }

    pub fn begin(&mut self, place: Place, now: Instant) {
        self.0.insert(place, now + PAUSE);
    }

    /// None: it has no pause.
    pub fn end(&self, place: &Place) -> Option<Instant> {
        self.0.get(place).copied()
    }
}

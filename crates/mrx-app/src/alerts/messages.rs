//! When the message of a program becomes an alert. A server can send as many as it wants.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::Now;

/// One tab shows no more than one message in this time.
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Messages {
    /// The tabs with a message that nobody has heard of.
    waiting: BTreeSet<u64>,
    /// When a tab has shown one, as long as its pause lasts.
    shown: BTreeMap<u64, Instant>,
}

impl Messages {
    pub fn arrived(&mut self, tab: u64) {
        self.waiting.insert(tab);
    }

    pub fn is_waiting(&self, tab: u64) -> bool {
        self.waiting.contains(&tab)
    }

    /// The tabs that show their message now. One that somebody sees, or that must not speak, loses
    /// it for good.
    pub fn due(&mut self, now: &Now<'_>) -> Vec<u64> {
        self.waiting.retain(|tab| now.may_speak(*tab));
        self.shown.retain(|_, then| *then + PAUSE > now.now);
        let due = self.waiting.iter().copied();
        let due: Vec<_> = due.filter(|tab| !self.shown.contains_key(tab)).collect();
        for tab in &due {
            self.waiting.remove(tab);
            self.shown.insert(*tab, now.now);
        }
        due
    }

    /// Call it after `due`.
    pub fn next(&self) -> Option<Instant> {
        let pauses = self.waiting.iter().filter_map(|tab| self.shown.get(tab));
        pauses.map(|then| *then + PAUSE).min()
    }
}

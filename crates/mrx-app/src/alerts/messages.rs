//! When the message of a program becomes an alert.

use std::collections::BTreeMap;
use std::time::Instant;

use super::Now;
use super::news::Speaker;
use super::pauses::Pauses;

#[derive(Default)]
pub(super) struct Messages {
    /// By tab: who has a message that nobody has heard of.
    waiting: BTreeMap<u64, Speaker>,
    pauses: Pauses<u64>,
}

impl Messages {
    pub fn arrived(&mut self, speaker: Speaker) {
        self.waiting.insert(speaker.tab, speaker);
    }

    pub fn is_waiting(&self, tab: u64) -> bool {
        self.waiting.contains_key(&tab)
    }

    /// Those that show their message now. One that somebody sees, that must not speak or that is
    /// gone loses it for good.
    pub fn due(&mut self, now: &Now<'_>) -> Vec<Speaker> {
        self.waiting.retain(|_, speaker| now.may_speak(speaker));
        self.pauses.forget_old(now.now);
        let due = self.waiting.values().copied();
        let due: Vec<_> = due
            .filter(|speaker| self.pauses.end(&speaker.tab).is_none())
            .collect();
        for speaker in &due {
            self.waiting.remove(&speaker.tab);
            self.pauses.begin(speaker.tab, now.now);
        }
        due
    }

    /// Call it after `due`.
    pub fn next(&self) -> Option<Instant> {
        let tabs = self.waiting.keys();
        tabs.filter_map(|tab| self.pauses.end(tab)).min()
    }
}

//! What nobody has heard of yet, and when that has to change.

use std::time::Instant;

use super::{About, Alerts, HELD, Now};

impl Alerts {
    /// The questions that somebody has to hear of if they last.
    pub(super) fn untold(&self, now: &Now<'_>) -> impl Iterator<Item = About> {
        let waiting = now.waiting.iter().map(About::waits);
        // A person who types there knows of it.
        let calls =
            waiting.filter(|about| now.needs(about) && !now.looked_at.contains(&about.place));
        calls.filter(|about| !self.told.contains(about))
    }

    /// Also those whose place has a pause.
    pub(super) fn untold_ends(&self, now: &Now<'_>) -> impl Iterator<Item = About> {
        let ends = now.ends().map(|(about, _)| about);
        ends.filter(|about| !self.told.contains(about))
    }

    /// When to decide again without a change. Call it after `decide`.
    pub fn next(&self, now: &Now<'_>) -> Option<Instant> {
        let questions = self.untold(now).map(|about| about.heard + HELD);
        let ends = self.untold_ends(now);
        let ends = ends.filter_map(|about| self.pauses.end(&about.place));
        questions.chain(ends).chain(self.messages.next()).min()
    }
}

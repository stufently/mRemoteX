//! The agents that have finished or stopped with an error, and nobody has seen it.

use std::time::Instant;

use mrx_agent::{Raw, Stamp, Status};
use mrx_core::Agent;

use super::entry::Entry;
use super::question::{Before, Stamps};
use super::waiting::Place;
use super::{Agents, Sessions, drawn};

/// One end of one agent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct End {
    /// It was an error.
    pub has_failed: bool,
    /// When this program has heard of it. With the place it tells two ends apart.
    pub heard: Instant,
    /// Otherwise it was over before anybody looked.
    pub is_new: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ended {
    pub agent: Agent,
    pub place: Place,
    pub end: End,
}

/// The same end comes again with each poll. What tmux or a tab tells has no stamp.
pub(super) type Stamped = (End, Option<Stamp>);

/// `is_known`: there was a report before this one.
pub(super) fn next(
    last: Option<Stamped>,
    raw: Option<&Raw>,
    stamps: &Stamps,
    (before, is_known): (Before, bool),
    now: Instant,
) -> Option<Stamped> {
    let raw = raw.filter(|raw| !raw.maybe)?;
    let has_failed = match raw.status {
        Status::Done => false,
        Status::Error => true,
        _ => return None,
    };
    let is_same = |(end, stamp): &Stamped| end.has_failed == has_failed && *stamp == stamps.now;
    Some(last.filter(is_same).unwrap_or_else(|| {
        let is_new = match before {
            Before::Nothing => false,
            // It can have been there all the time.
            Before::Lost => is_known,
            Before::Answer => true,
        };
        let end = End {
            has_failed,
            heard: now,
            is_new,
        };
        (end, stamps.now.clone())
    }))
}

impl Agents {
    /// Also those that are no news. An end that can still be taken back is not among them.
    pub fn ended(&self) -> &[Ended] {
        &self.drawn.ended
    }

    /// What a person has in front now: the tab, and its pane if it shows a session of tmux. Empty:
    /// the window is not in use.
    pub fn looked_at(&self) -> &[Place] {
        &self.drawn.looked_at
    }

    pub(super) fn find_ended(
        &self,
        sessions: &Sessions,
        drawn: &drawn::Drawn,
        now: Instant,
    ) -> Vec<Ended> {
        let panes = self.panes.iter();
        let panes = panes.filter(|(id, _)| drawn::live(sessions, id.server).is_some());
        let panes = panes.map(|(id, entry)| (Place::Pane(*id), entry));
        let tabs = self.tabs.iter();
        let tabs = tabs.filter(|(id, _)| drawn.counted.contains(id));
        let all = panes.chain(tabs.map(|(id, entry)| (Place::Tab(*id), entry)));
        let ended = all.filter_map(|(place, entry): (_, &Entry)| {
            let (agent, end) = (entry.agent, entry.ended(now)?);
            Some(Ended { agent, place, end })
        });
        ended.collect()
    }

    pub(super) fn find_looked_at(&self, sessions: &Sessions) -> Vec<Place> {
        let Some(id) = self.open.on_screen else {
            return Vec::new();
        };
        let mut tabs = self.open.tabs.iter();
        let tab = tabs.find(|tab| tab.id == id);
        let pane = tab.and_then(|tab| self.pane_in(tab, sessions));
        let pane = pane.map(Place::Pane);
        [Place::Tab(id)].into_iter().chain(pane).collect()
    }
}

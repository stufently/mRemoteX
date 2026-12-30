//! The agents that surely wait for a person.

use std::time::{Duration, Instant};

use mrx_agent::PaneId;
use mrx_core::Agent;

use super::{Agents, entry::Entry};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "nothing counts them yet"))]
pub struct Waiting {
    pub agent: Agent,
    pub place: Place,
    since: Instant,
    /// How long it had already waited then.
    before: Duration,
}

/// Where the agent is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "nothing goes there yet"))]
pub enum Place {
    Pane(PaneId),
    /// Without tmux.
    Tab(u64),
}

impl Agents {
    /// The one that waits longest comes first. No guesses, and nothing without data.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing counts them yet"))]
    pub fn waiting(&self) -> Vec<Waiting> {
        let panes = self.panes.iter().filter(|(id, _)| {
            let server = self.drawn.servers.get(&id.server);
            server.is_some_and(|server| server.is_live)
        });
        let panes = panes.filter_map(|(id, entry)| waiting(entry, Place::Pane(*id)));
        let tabs = self.tabs.iter();
        let tabs = tabs.filter(|(id, _)| self.drawn.counted.contains(id));
        let tabs = tabs.filter_map(|(id, entry)| waiting(entry, Place::Tab(*id)));
        let mut all: Vec<_> = panes.chain(tabs).collect();
        // The same as `since - before`, but no moment can be before the start of the computer.
        all.sort_by(|a, b| (a.since + b.before).cmp(&(b.since + a.before)));
        all
    }
}

#[cfg_attr(not(test), expect(dead_code, reason = "nothing counts them yet"))]
fn waiting(entry: &Entry, place: Place) -> Option<Waiting> {
    let (since, before) = entry.waits()?;
    Some(Waiting {
        agent: entry.agent,
        place,
        since,
        before,
    })
}

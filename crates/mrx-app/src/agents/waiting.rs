//! The agents that surely wait for a person.

use std::time::{Duration, Instant};

use gpui_kit::App;
use mrx_agent::PaneId;
use mrx_core::{Agent, NodeId};
use mrx_tmux::SessionKey;
use mrx_tmux::pane::PaneTarget;

use super::question::Question;
use super::{Agents, entry::Entry};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Waiting {
    pub agent: Agent,
    pub place: Place,
    /// A person already types an answer.
    pub is_answered: bool,
    pub question: Question,
    /// How long it had already waited when this program heard of it.
    pub before: Duration,
}

/// Where the agent is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Place {
    Pane(PaneId),
    /// Without tmux.
    Tab(u64),
}

/// An agent and since when it waits: later it can wait again for something else.
pub type Visit = (Place, Instant);

impl Agents {
    /// The one that waits longest comes first. No guesses, and nothing without data.
    pub fn waiting(&self) -> Vec<Waiting> {
        let panes = self.panes.iter();
        let panes = panes.filter(|(id, _)| self.is_heard(id.server));
        let panes = panes.filter_map(|(id, entry)| waiting(entry, Place::Pane(*id)));
        let tabs = self.tabs.iter();
        let tabs = tabs.filter(|(id, _)| self.drawn.counted.contains(id));
        let tabs = tabs.filter_map(|(id, entry)| waiting(entry, Place::Tab(*id)));
        let mut all: Vec<_> = panes.chain(tabs).collect();
        // The same as `since - before`, but no moment can be before the start of the computer.
        all.sort_by(|a, b| {
            let (one, other) = (a.question.since + b.before, b.question.since + a.before);
            one.cmp(&other)
        });
        all
    }

    /// Those that waited or had finished when their server was heard for the last time.
    pub fn unheard(&self) -> Vec<Place> {
        let panes = self.panes.iter();
        let panes = panes.filter(|(id, entry)| !self.is_heard(id.server) && entry.is_news());
        panes.map(|(id, _)| Place::Pane(*id)).collect()
    }

    /// Goes round: the one that waits longest of those that were not given yet. `below` as for
    /// `waiting_below`.
    pub fn next_waiting(&mut self, below: Option<NodeId>, cx: &App) -> Option<Place> {
        let visits = |waiting: Vec<Waiting>| -> Vec<Visit> {
            let waiting = waiting.into_iter();
            waiting
                .map(|agent| (agent.place, agent.question.since))
                .collect()
        };
        let all = visits(self.waiting());
        self.visited.retain(|visit| all.contains(visit));
        let here = visits(self.waiting_below(below, cx));
        let next = here.iter().find(|visit| !self.visited.contains(visit));
        if next.is_none() {
            self.visited.retain(|visit| !here.contains(visit));
        }
        let next = next.or(here.first())?;
        self.visited.push(*next);
        Some(next.0)
    }

    /// The session to name for this pane and to open, and where the agent is in it. All sessions of a
    /// group have the pane. One that a tab shows comes first.
    pub fn session_of(&self, pane: PaneId) -> Option<(SessionKey, PaneTarget)> {
        let is_open = |session| {
            let mut tabs = self.open.tabs.iter();
            tabs.any(|tab| tab.session == Some(session) && tab.server == Some(pane.server))
        };
        self.sessions_with(pane)
            .min_by_key(|(session, _)| !is_open(*session))
    }

    /// The live sessions that have an agent in this pane, and where it is.
    fn sessions_with(&self, pane: PaneId) -> impl Iterator<Item = (SessionKey, PaneTarget)> {
        let server = self.drawn.servers.get(&pane.server);
        let sessions = server.into_iter().flat_map(|server| &server.sessions);
        let sessions = sessions.filter(move |(key, _)| {
            (key.server_pid, key.server_start) == (pane.server_pid, pane.server_start)
        });
        sessions.filter_map(move |(key, panes)| {
            let found = panes.iter().find(|found| found.pane == pane.pane)?;
            let (window, pane) = (found.window, found.pane);
            Some((*key, PaneTarget { window, pane }))
        })
    }
}

fn waiting(entry: &Entry, place: Place) -> Option<Waiting> {
    let (question, before) = entry.waits()?;
    Some(Waiting {
        agent: entry.agent,
        place,
        is_answered: entry.is_answered(),
        question,
        before,
    })
}

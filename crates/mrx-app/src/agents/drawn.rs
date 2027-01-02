//! What everybody sees of the agents. Only this is compared, so an answer that changes nothing here
//! draws nothing.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::Instant;

use mrx_agent::{Status, summary};
use mrx_core::{Agent, NodeId};
use mrx_tmux::SessionKey;
use mrx_tmux::poll::Place;
use mrx_tmux::watch::Rows;

use super::ended::Ended;
use super::entry::Sign;
use super::waiting::Place as Where;
use super::{Agents, TabNow, pane_id};
use crate::tmux::Sessions;

#[derive(Default, PartialEq, Eq)]
pub struct Drawn {
    pub servers: BTreeMap<NodeId, OfServer>,
    /// Of the tabs without tmux.
    pub tabs: BTreeMap<u64, Sign>,
    /// Those of them that count. The others are also in a pane.
    pub counted: BTreeSet<u64>,
    /// Nobody draws these two, but the alerts go by them.
    pub ended: Vec<Ended>,
    pub looked_at: Vec<Where>,
}

#[derive(Default, PartialEq, Eq)]
pub struct OfServer {
    /// The last answer is good. Otherwise nobody knows what the agents do now.
    pub is_live: bool,
    pub sessions: BTreeMap<SessionKey, Vec<InPane>>,
    pub all: Option<(Status, bool)>,
    pub without_row: Option<(Status, bool)>,
}

/// An agent in a session. The numbers are those of tmux.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InPane {
    pub window: u32,
    pub pane: u32,
    /// Where a person finds it.
    pub place: Place,
    pub sign: Sign,
}

impl Agents {
    pub(super) fn draw(&self, sessions: &Sessions, now: Instant) -> Drawn {
        let mut drawn = Drawn::default();
        for tab in &self.open.tabs {
            let entry = self.tabs.get(&tab.id);
            if let Some((entry, sign)) = entry.and_then(|entry| Some((entry, entry.sign(now)?))) {
                drawn.tabs.insert(tab.id, sign);
                if !self.is_twice(tab, entry.agent, sessions) {
                    drawn.counted.insert(tab.id);
                }
            }
        }
        for server in sessions.servers() {
            let of_server = self.draw_server(server, sessions, &drawn, now);
            drawn.servers.insert(server, of_server);
        }
        drawn.ended = self.find_ended(sessions, &drawn, now);
        drawn.looked_at = self.find_looked_at(sessions);
        drawn
    }

    fn draw_server(
        &self,
        server: NodeId,
        sessions: &Sessions,
        drawn: &Drawn,
        now: Instant,
    ) -> OfServer {
        let live = live(sessions, server);
        let of_sessions = live.unwrap_or_default().iter().map(|session| {
            let panes = session.panes.iter().filter_map(|pane| {
                let entry = self.panes.get(&pane_id(server, &session.key, pane.pane))?;
                Some(InPane {
                    window: pane.window,
                    pane: pane.pane,
                    place: pane.place.clone(),
                    sign: entry.sign(now)?,
                })
            });
            (session.key, panes.collect::<Vec<_>>())
        });
        let of_sessions = of_sessions.filter(|(_, agents)| !agents.is_empty());
        let of_sessions: BTreeMap<_, _> = of_sessions.collect();
        let tabs = self.open.tabs.iter().filter(|tab| {
            let is_here = tab.server == Some(server);
            is_here && drawn.counted.contains(&tab.id)
        });
        let tabs = tabs.filter_map(|tab| drawn.tabs.get(&tab.id));
        let tabs: Vec<_> = tabs.map(|sign| &sign.shown).collect();
        let mut panes = HashSet::new();
        let in_panes = of_sessions.values().flatten();
        // The sessions of one group have the same panes.
        let in_panes = in_panes.filter(|found| panes.insert(found.pane));
        let in_panes = in_panes.map(|found| &found.sign.shown);
        OfServer {
            is_live: live.is_some(),
            all: summary(in_panes.chain(tabs.iter().copied())),
            without_row: summary(tabs.iter().copied()),
            sessions: of_sessions,
        }
    }

    /// Somebody has started tmux 3.9 in a tab without it: that passes on the state of its active
    /// pane, and the poll has the pane, too. What tells is a client that is none of our tabs, with
    /// the same agent on its screen.
    fn is_twice(&self, tab: &TabNow, agent: Agent, sessions: &Sessions) -> bool {
        let Some(server) = tab.server.filter(|id| live(sessions, *id).is_some()) else {
            return false;
        };
        let mut clients = self.clients.get(&server).into_iter().flatten();
        clients.any(|client| {
            let on_screen = self.panes.get(&client.pane);
            let is_same = on_screen.is_some_and(|entry| entry.agent == agent);
            is_same && !client.is_ours && !self.is_open(client.pid, server)
        })
    }
}

/// None: the last answer is an old one, or there was none.
pub fn live(sessions: &Sessions, server: NodeId) -> Option<&[mrx_tmux::poll::Session]> {
    match sessions.rows(server) {
        Rows::Live(sessions) => Some(sessions),
        Rows::None | Rows::NoData(_) | Rows::Disconnected(_) => None,
    }
}

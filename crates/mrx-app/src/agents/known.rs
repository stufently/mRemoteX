//! What is surely known, for the alerts.

use std::time::Instant;

use gpui_kit::App;
use mrx_core::{Agent, NodeId};
use mrx_tmux::SessionKey;

use super::waiting::Place;
use super::{Agents, InPane};

impl Agents {
    /// Whether there is any agent, with a connection that works.
    pub fn is_any(&self) -> bool {
        let mut servers = self.drawn.servers.values();
        !self.drawn.tabs.is_empty() || servers.any(|server| !server.sessions.is_empty())
    }

    /// What the agent there has written about what it does now. It can be anything: clean it, and
    /// never put it into a log.
    pub fn message_at(&self, place: Place, now: Instant) -> Option<String> {
        let entry = match place {
            Place::Pane(pane) => self.panes.get(&pane),
            Place::Tab(tab) => self.tabs.get(&tab),
        };
        entry?.message(now)
    }

    /// The agent in front of this tab, if it does not say what it does and is alone there: then a message
    /// from the tab can only be its own.
    pub fn silent_in(&self, tab: u64, cx: &App) -> Option<(Agent, Place)> {
        let mut tabs = self.open.tabs.iter();
        let open = tabs.find(|open| open.id == tab)?;
        let (agent, sign, place) = match (open.server, open.session) {
            (Some(server), Some(session)) => {
                let pane = self.pane_in(open, self.sessions.read(cx))?;
                let agents = self.of_session(server, &session);
                let here = agents.iter().find(|agent| agent.pane == pane.pane)?;
                let is_here = |agent: &&InPane| agent.window == here.window;
                if agents.iter().filter(is_here).count() > 1 {
                    return None;
                }
                let agent = self.panes.get(&pane)?.agent;
                (agent, &here.sign, Place::Pane(pane))
            }
            _ => {
                let agent = self.tabs.get(&tab)?.agent;
                (agent, self.drawn.tabs.get(&tab)?, Place::Tab(tab))
            }
        };
        (!sign.is_known).then_some((agent, place))
    }

    /// Whether an agent of this tab surely says what it does. `session` as for `of_tab`.
    pub fn has_status(&self, tab: u64, session: Option<(NodeId, SessionKey)>) -> bool {
        match session {
            Some((server, session)) => {
                let mut agents = self.of_session(server, &session).iter();
                agents.any(|agent| agent.sign.is_known)
            }
            None => self.drawn.tabs.get(&tab).is_some_and(|sign| sign.is_known),
        }
    }
}

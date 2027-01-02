//! What is surely known, for the alerts.

use std::time::Instant;

use mrx_agent::Status;
use mrx_core::NodeId;
use mrx_tmux::SessionKey;

use super::Agents;
use super::entry::Sign;
use super::waiting::Place;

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

    /// Whether an agent of this tab surely says what it does. `session` as for `of_tab`.
    pub fn has_status(&self, tab: u64, session: Option<(NodeId, SessionKey)>) -> bool {
        let is_sure = |sign: &Sign| {
            let shown = &sign.shown;
            !shown.guess && shown.status != Status::Unknown
        };
        match session {
            Some((server, session)) => {
                let mut agents = self.of_session(server, &session).iter();
                agents.any(|agent| is_sure(&agent.sign))
            }
            None => self.drawn.tabs.get(&tab).is_some_and(is_sure),
        }
    }
}

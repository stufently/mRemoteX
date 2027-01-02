//! What is surely known, for the alerts.

use mrx_agent::Status;
use mrx_core::NodeId;
use mrx_tmux::SessionKey;

use super::Agents;
use super::entry::Sign;

impl Agents {
    /// Whether there is any agent, with a connection that works.
    pub fn is_any(&self) -> bool {
        let mut servers = self.drawn.servers.values();
        !self.drawn.tabs.is_empty() || servers.any(|server| !server.sessions.is_empty())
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

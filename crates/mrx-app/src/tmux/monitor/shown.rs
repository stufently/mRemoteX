//! What can be seen of a server.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mrx_tmux::SessionKey;
use mrx_tmux::poll::{Found, PollProblem};
use mrx_tmux::watch::Rows;

use super::super::{Client, Unknown};
use super::server::Server;

/// Who shows a session.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// A tab here.
    Open,
    /// Only somebody else.
    InUse,
}

/// What the tree and the menus are made of.
#[derive(PartialEq, Eq)]
pub struct Shown {
    pub rows: Rows,
    open: BTreeSet<SessionKey>,
    pub others: BTreeMap<SessionKey, u32>,
    pub why: Option<Unknown>,
}

impl Shown {
    pub fn state(&self, key: &SessionKey) -> Option<State> {
        if self.open.contains(key) {
            return Some(State::Open);
        }
        let others = self.others.get(key).copied();
        others.filter(|others| *others > 0).map(|_| State::InUse)
    }
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            rows: Rows::None,
            open: BTreeSet::new(),
            others: BTreeMap::new(),
            why: None,
        }
    }
}

impl Server {
    /// Whether something that can be seen has changed.
    pub fn look_again(&mut self) -> bool {
        let rows = self.watch.state();
        let why = self.problem.filter(|problem| match rows {
            Rows::NoData(_) => true,
            Rows::None => matches!(
                problem,
                Unknown::Answer(PollProblem::NoTmux | PollProblem::TooOld)
            ),
            Rows::Live(_) | Rows::Disconnected(_) => false,
        });
        let now = Shown {
            rows,
            open: self.open.iter().map(|(key, _)| *key).collect(),
            others: self.others.clone(),
            why,
        };
        let is_other = self.shown != now;
        self.shown = now;
        is_other
    }
}

/// How many clients of others show each session. Without the list of the clients every tab here
/// counts as one of them.
pub fn others(found: &Found, open: &[(SessionKey, Arc<Client>)]) -> BTreeMap<SessionKey, u32> {
    let shows = |(key, client): &(SessionKey, Arc<Client>), session: &SessionKey| match (
        client.pid(),
        &found.clients,
    ) {
        (Some(pid), Some(clients)) => clients
            .iter()
            .any(|client| (client.pid, client.session) == (pid, session.id)),
        _ => key == session,
    };
    let sessions = found.sessions.iter().map(|session| {
        let ours = open.iter().filter(|tab| shows(tab, &session.key)).count();
        let ours = u32::try_from(ours).unwrap_or(u32::MAX);
        (session.key, session.attached.saturating_sub(ours))
    });
    sessions.collect()
}

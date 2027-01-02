//! What the tree shows of the sessions under the servers. Only what is drawn is compared, so an
//! answer that changes nothing else moves nothing.

use std::collections::BTreeMap;

use gpui_kit::{Context, SharedString};
use mrx_agent::Status;
use mrx_core::{NodeId, SessionState};
use mrx_tmux::SessionKey;
use mrx_tmux::watch::Rows;

use super::TreeView;
use crate::agents::{Agents, InPane, InTab};
use crate::strings;
use crate::tmux::{Sessions, State, known_sessions};
use crate::visible::visible_text;

/// A row of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowId {
    Node(NodeId),
    /// On this server. Not its name: that can change.
    Session(NodeId, SessionKey),
    /// In this pane of the session.
    Agent(NodeId, SessionKey, u32),
    /// The agent in this tab without tmux.
    Tab(NodeId, u64),
}

impl RowId {
    /// The library names its rows with texts.
    pub fn key(self) -> SharedString {
        match self {
            Self::Node(id) => id.to_string().into(),
            Self::Session(server, key) => {
                let SessionKey {
                    server_pid,
                    server_start,
                    id,
                    created,
                } = key;
                format!("{server}/{server_pid}-{server_start}-{id}-{created}").into()
            }
            Self::Agent(server, key, pane) => {
                format!("{}/{pane}", Self::Session(server, key).key()).into()
            }
            Self::Tab(server, tab) => format!("{server}/tab-{tab}").into(),
        }
    }

    /// The row to select when this one has gone.
    pub fn session(self) -> Option<Self> {
        match self {
            Self::Agent(server, key, _) => Some(Self::Session(server, key)),
            Self::Node(_) | Self::Session(..) | Self::Tab(..) => None,
        }
    }

    /// The node itself, or the server of the others.
    pub fn node(self) -> NodeId {
        match self {
            Self::Node(id) | Self::Session(id, _) | Self::Agent(id, ..) | Self::Tab(id, _) => id,
        }
    }

    pub fn only_node(self) -> Option<NodeId> {
        match self {
            Self::Node(id) => Some(id),
            Self::Session(..) | Self::Agent(..) | Self::Tab(..) => None,
        }
    }
}

/// What the tree shows under one server.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Branch {
    /// The agents without a session.
    pub tabs: Vec<InTab>,
    pub sessions: Vec<SessionRow>,
    /// Of the server itself, when there is no row that could say it.
    pub caption: Option<&'static str>,
    /// The most important status here, and whether it is a guess.
    pub agents: Option<(Status, bool)>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub key: SessionKey,
    /// Safe to show.
    pub name: SharedString,
    pub state: Option<State>,
    pub is_pinned: bool,
    /// Nobody knows whether it is still there, and this says why.
    pub old: Option<&'static str>,
    pub agents: Vec<InPane>,
}

impl SessionRow {
    /// What its icon or the text in the place of that says.
    pub fn words(&self) -> Option<&'static str> {
        self.old.or(self.state.map(|state| match state {
            State::Open => strings::SESSION_OPEN,
            State::InUse => strings::SESSION_IN_USE,
        }))
    }

    /// One agent has no row for itself.
    pub fn only_agent(&self) -> Option<&'static str> {
        match self.agents.as_slice() {
            [only] => Some(strings::agent_name(only.sign.shown.agent)),
            _ => None,
        }
    }
}

/// Only the servers with something to show. What is pinned comes first, then what is open in a
/// tab here. The rest stays as the server lists it.
pub fn branches(
    sessions: &Sessions,
    agents: &Agents,
    saved: &SessionState,
) -> BTreeMap<NodeId, Branch> {
    let branches = sessions.servers().map(|server| {
        let rows = sessions.rows(server);
        let old = match rows {
            Rows::None | Rows::Live(_) => None,
            Rows::NoData(_) => Some(strings::NO_DATA),
            Rows::Disconnected(_) => Some(strings::DISCONNECTED),
        };
        let known = known_sessions(rows).iter();
        let mut known: Vec<_> = known
            .map(|session| SessionRow {
                key: session.key,
                name: visible_text(&session.name).into(),
                state: sessions.state(server, &session.key),
                // By its real name: two can look the same.
                is_pinned: saved.is_pinned(server, &session.name),
                old,
                agents: agents.of_session(server, &session.key).to_vec(),
            })
            .collect();
        known.sort_by_key(|session| (!session.is_pinned, session.state != Some(State::Open)));
        let caption = old.filter(|_| known.is_empty());
        let branch = Branch {
            tabs: agents.in_tabs(server).collect(),
            sessions: known,
            caption,
            agents: agents.of_server(server),
        };
        (server, branch)
    });
    branches
        .filter(|(_, branch)| *branch != Branch::default())
        .collect()
}

impl TreeView {
    pub(super) fn session(&self, server: NodeId, key: &SessionKey) -> Option<&SessionRow> {
        let mut sessions = self.branches.get(&server)?.sessions.iter();
        sessions.find(|session| session.key == *key)
    }

    pub(super) fn tab(&self, server: NodeId, tab: u64) -> Option<&InTab> {
        let mut tabs = self.branches.get(&server)?.tabs.iter();
        tabs.find(|found| found.id == tab)
    }

    /// The sessions of the servers have been asked for again, an agent does something else, or a
    /// session was pinned.
    pub(super) fn follow_sessions(&mut self, cx: &mut Context<Self>) {
        let saved = &self.workspace.read(cx).document.session;
        let now = branches(self.sessions.read(cx), self.agents.read(cx), saved);
        if self.branches != now {
            self.branches = now;
            self.rebuild(cx);
        }
    }
}

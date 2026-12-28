//! What the tree shows of the sessions under the servers. Only what is drawn is compared, so an
//! answer that changes nothing else moves nothing.

use std::collections::BTreeMap;

use gpui_kit::{Context, SharedString};
use mrx_core::NodeId;
use mrx_tmux::SessionKey;
use mrx_tmux::watch::Rows;

use super::TreeView;
use crate::strings;
use crate::tmux::{Sessions, State, known_sessions};
use crate::visible::visible_text;

/// A row of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowId {
    Node(NodeId),
    /// On this server. Not its name: that can change.
    Session(NodeId, SessionKey),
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
        }
    }

    /// The node itself, or the server of the session.
    pub fn node(self) -> NodeId {
        match self {
            Self::Node(id) | Self::Session(id, _) => id,
        }
    }

    pub fn only_node(self) -> Option<NodeId> {
        match self {
            Self::Node(id) => Some(id),
            Self::Session(..) => None,
        }
    }
}

/// What the tree shows of the sessions of one server.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Branch {
    pub sessions: Vec<SessionRow>,
    /// Of the server itself, when there is no row that could say it.
    pub caption: Option<&'static str>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub key: SessionKey,
    /// Safe to show.
    pub name: SharedString,
    pub caption: Option<&'static str>,
    /// Nobody knows whether it is still there.
    pub is_old: bool,
}

/// Only the servers with something to show.
pub fn branches(sessions: &Sessions) -> BTreeMap<NodeId, Branch> {
    let branches = sessions.servers().map(|server| {
        let rows = sessions.rows(server);
        let old = match rows {
            Rows::None | Rows::Live(_) => None,
            Rows::NoData(_) => Some(strings::NO_DATA),
            Rows::Disconnected(_) => Some(strings::DISCONNECTED),
        };
        let known = known_sessions(rows).iter();
        let known: Vec<_> = known
            .map(|session| SessionRow {
                key: session.key,
                name: visible_text(&session.name).into(),
                caption: old.or_else(|| {
                    let state = sessions.state(server, &session.key)?;
                    Some(match state {
                        State::Open => strings::SESSION_OPEN,
                        State::InUse => strings::SESSION_IN_USE,
                    })
                }),
                is_old: old.is_some(),
            })
            .collect();
        let caption = old.filter(|_| known.is_empty());
        let sessions = known;
        (server, Branch { sessions, caption })
    });
    branches
        .filter(|(_, branch)| *branch != Branch::default())
        .collect()
}

impl TreeView {
    /// The sessions of the servers have been asked for again.
    pub(super) fn follow_sessions(&mut self, cx: &mut Context<Self>) {
        let now = branches(self.sessions.read(cx));
        if self.branches != now {
            self.branches = now;
            self.rebuild(cx);
        }
    }
}

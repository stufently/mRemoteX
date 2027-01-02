//! Which question of an agent is another one, also after a loss of its server.

use std::collections::HashSet;
use std::time::Instant;

use gpui_kit::App;
use mrx_agent::Stamp;
use mrx_core::NodeId;
use mrx_tmux::watch::Rows;

use super::Agents;
use super::entry::since_1970;

/// What was known of a server before its answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Before {
    /// This is its first answer. Who has finished there did so before anybody looked.
    Nothing,
    /// The connection was lost since the last answer.
    Lost,
    Answer,
}

/// What tells the last two reports of one agent apart.
pub struct Stamps {
    pub now: Option<Stamp>,
    pub last: Option<Stamp>,
    /// False also without a text.
    pub has_same_text: bool,
}

/// One question. A wait can have several: what happened without a connection counts anew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Question {
    /// Since when the agent waits.
    pub since: Instant,
    /// When this program has heard of the question. With the place it tells two questions apart.
    pub heard: Instant,
}

/// The last answer of a server.
pub(super) struct Heard {
    is_lost: bool,
}

impl Question {
    /// `last`: the question of the same wait, if there was one. Whether a person has already heard
    /// of it is for the alerts to know.
    pub fn next(
        last: Option<Self>,
        since: Instant,
        now: Instant,
        before: Before,
        stamps: &Stamps,
    ) -> Self {
        let is_other = match (&stamps.now, &stamps.last) {
            _ if before != Before::Lost => false,
            (Some(now), Some(last)) => since_1970(now) > since_1970(last),
            // tmux 3.9 sends no time. One call too many is better than a question nobody hears of.
            _ => !stamps.has_same_text,
        };
        last.filter(|_| !is_other)
            .unwrap_or(Self { since, heard: now })
    }
}

impl Agents {
    /// The server has answered.
    pub(super) fn heard_from(&mut self, server: NodeId) -> Before {
        match self.heard.insert(server, Heard { is_lost: false }) {
            None => Before::Nothing,
            Some(Heard { is_lost: true }) => Before::Lost,
            Some(_) => Before::Answer,
        }
    }

    /// Call it after each change of the servers.
    pub(super) fn note_losses(&mut self, cx: &App) {
        let sessions = self.sessions.read(cx);
        let known: HashSet<_> = sessions.servers().collect();
        self.heard.retain(|id, _| known.contains(id));
        for (id, heard) in &mut self.heard {
            // It stays so until the next answer: the row of the server is good again before that.
            heard.is_lost |= matches!(sessions.rows(*id), Rows::None | Rows::Disconnected(_));
        }
    }

    /// Its last answer still counts.
    pub(super) fn is_heard(&self, server: NodeId) -> bool {
        let server = self.drawn.servers.get(&server);
        server.is_some_and(|server| server.is_live)
    }
}

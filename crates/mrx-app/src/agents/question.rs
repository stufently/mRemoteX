//! Which question of an agent is news for a person who is elsewhere.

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
    /// This is its first answer. Who waits there did so before anybody looked.
    Nothing,
    /// The connection was lost since the last answer, which came at this time of the server, in
    /// seconds since 1970.
    Lost {
        clock: u64,
    },
    Answer,
}

/// The stamps of the reports of one agent.
pub struct Stamps {
    pub now: Option<Stamp>,
    /// Of the report before. Outer None: nobody knew this agent.
    pub last: Option<Option<Stamp>>,
}

/// One question. A wait can have several: what happened without a connection counts anew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Question {
    /// Since when the agent waits.
    pub since: Instant,
    /// When this program has heard of the question. With the place it tells two questions apart.
    pub heard: Instant,
    /// Otherwise nobody is called for it.
    pub is_new: bool,
}

/// The last answer of a server.
pub(super) struct Heard {
    clock: u64,
    is_lost: bool,
}

impl Question {
    /// `last`: the question of the same wait, if there was one.
    pub fn next(
        last: Option<Self>,
        since: Instant,
        now: Instant,
        before: Before,
        stamps: &Stamps,
    ) -> Self {
        let first = Self {
            since,
            heard: now,
            is_new: true,
        };
        let old = Self {
            is_new: false,
            ..last.unwrap_or(first)
        };
        match (before, last) {
            (Before::Nothing, _) => old,
            (Before::Answer, last) => last.unwrap_or(first),
            (Before::Lost { clock }, None) if stamps.last.is_none() => {
                let is_older = |stamp| since_1970(stamp).as_secs() < clock;
                match stamps.now.as_ref().is_some_and(is_older) {
                    true => old,
                    false => first,
                }
            }
            // It did not wait before.
            (Before::Lost { .. }, None) => first,
            (Before::Lost { .. }, Some(_)) => {
                let last = stamps.last.as_ref().and_then(Option::as_ref);
                let nanos = |stamp: Option<&Stamp>| stamp.map(since_1970);
                match nanos(stamps.now.as_ref()) > nanos(last) {
                    true => first,
                    false => old,
                }
            }
        }
    }
}

impl Agents {
    /// The server has answered at this time of its clock.
    pub(super) fn heard_from(&mut self, server: NodeId, clock: u64) -> Before {
        let heard = Heard {
            clock,
            is_lost: false,
        };
        match self.heard.insert(server, heard) {
            None => Before::Nothing,
            Some(Heard { clock, is_lost }) if is_lost => Before::Lost { clock },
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
        let is_live = self.drawn.servers.get(&server);
        let is_lost = self.heard.get(&server).is_none_or(|heard| heard.is_lost);
        is_live.is_some_and(|server| server.is_live) && !is_lost
    }
}

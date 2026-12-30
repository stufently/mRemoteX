//! Which question of an agent is news for a person who is elsewhere.

use std::time::Instant;

use mrx_agent::Stamp;
use mrx_core::NodeId;

use super::Agents;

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
    pub fn next(_: Option<Self>, since: Instant, now: Instant, _: Before, _: &Stamps) -> Self {
        Self {
            since,
            heard: now,
            is_new: true,
        }
    }
}

impl Agents {
    /// The server has answered at this time of its clock.
    pub(super) fn heard_from(&mut self, _: NodeId, _: u64) -> Before {
        Before::Answer
    }
}

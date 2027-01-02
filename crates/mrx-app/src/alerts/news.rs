//! What an alert can be about, and what is known at the moment of a decision.

use std::time::Instant;

use mrx_core::Agent;
use mrx_tmux::SessionKey;

use crate::agents::ended::Ended;
use crate::agents::waiting::{Place, Waiting};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Waits,
    Ended { has_failed: bool },
}

/// One question or one end of one agent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct About {
    pub agent: Agent,
    pub place: Place,
    pub kind: Kind,
    pub(super) heard: Instant,
}

/// The programs of one connection of a tab. A message goes with them: after a new connection, or
/// with another session of tmux, a click on it would lead to something else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Speaker {
    pub tab: u64,
    pub attempt: u64,
    pub session: Option<SessionKey>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum News {
    /// Never empty, and all wait or all have ended. The one that waits longest comes first.
    Agents(Vec<About>),
    Message(Speaker),
}

/// The settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Wanted {
    pub waiting: bool,
    pub ended: bool,
    pub messages: bool,
}

pub struct Now<'a> {
    pub waiting: &'a [Waiting],
    pub ended: &'a [Ended],
    /// These waited or had finished when their server was lost. Nobody knows what they do now.
    pub unheard: &'a [Place],
    /// What a person has in front.
    pub looked_at: &'a [Place],
    /// Whose messages count. An agent can tell the same by its state and by a message, so
    /// one rule is for both: in a tab with an agent whose state is known only the state speaks.
    pub speaking: &'a [Speaker],
    pub wanted: Wanted,
    pub now: Instant,
}

impl About {
    pub(super) fn waits(waiting: &Waiting) -> Self {
        Self {
            agent: waiting.agent,
            place: waiting.place,
            kind: Kind::Waits,
            heard: waiting.question.heard,
        }
    }

    fn ended(ended: &Ended) -> Self {
        let has_failed = ended.end.has_failed;
        Self {
            agent: ended.agent,
            place: ended.place,
            kind: Kind::Ended { has_failed },
            heard: ended.end.heard,
        }
    }

    pub fn is_question(&self, waiting: &Waiting) -> bool {
        *self == Self::waits(waiting)
    }

    pub fn is_end(&self, ended: &Ended) -> bool {
        *self == Self::ended(ended)
    }
}

impl Now<'_> {
    /// Each end, and whether it is news.
    pub(super) fn ends(&self) -> impl Iterator<Item = (About, bool)> {
        let ended = self.ended.iter();
        ended.map(|ended| (About::ended(ended), ended.end.is_new))
    }

    pub(super) fn goes_on(&self, about: &About) -> bool {
        let waits = self.waiting.iter().any(|agent| about.is_question(agent));
        waits || self.ended.iter().any(|agent| about.is_end(agent))
    }

    /// Somebody wants to hear of it, and nobody has answered.
    pub(super) fn needs(&self, about: &About) -> bool {
        match about.kind {
            Kind::Waits => {
                let mut waiting = self.waiting.iter();
                let is_answered =
                    waiting.any(|agent| agent.is_answered && about.is_question(agent));
                self.wanted.waiting && !is_answered
            }
            Kind::Ended { .. } => self.wanted.ended,
        }
    }

    pub(super) fn may_speak(&self, speaker: &Speaker) -> bool {
        let is_seen = self.looked_at.contains(&Place::Tab(speaker.tab));
        self.wanted.messages && !is_seen && self.speaking.contains(speaker)
    }
}

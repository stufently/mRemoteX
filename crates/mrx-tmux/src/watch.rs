//! When to ask a server for its sessions, and over which connection. Whoever calls this has the
//! clock and the network.

mod connections;
mod rows;

use std::cell::Cell;
use std::time::{Duration, Instant};

use crate::poll::{Found, PollProblem};
use connections::{Connections, Own};
pub use rows::Rows;

/// From the beginning of a poll to the next one.
const PAUSE: Duration = Duration::from_secs(3);
/// After an answer that will hardly change soon.
const LONG_PAUSE: Duration = Duration::from_secs(30);
/// So many failures one after another mean that nothing is known any more.
const MAX_FAILURES: u32 = 3;

/// The polls of one server. There is never more than one at a time.
///
/// `C` names a connection and is never used again for another one. What comes from a
/// connection that has gone changes nothing.
pub struct Watch<C> {
    connections: Connections<C>,
    /// Whose answer is awaited.
    asking: Option<C>,
    /// None: at once.
    due: Option<Instant>,
    /// One after another, over all connections.
    failures: u32,
    /// Whether the last answer made the pause long.
    slow: bool,
    /// `next` changes it: only so it can say `OpenOwn` once.
    own: Cell<Own>,
    rows: Rows,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next<C> {
    /// Send the poll and call `begun`.
    Poll(C),
    /// Nothing before this moment.
    At(Instant),
    /// All connections are busy: open one that is only for polls and asks nobody anything.
    /// This is said once, so it must end with `connected` or `own_failed`, also when nobody
    /// wants the connection any more.
    OpenOwn,
    /// Nothing until something happens.
    Idle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PollFailure {
    /// The connection has no room for a command. It is asked again only without a better one.
    NoChannel,
    Problem(PollProblem),
    /// No answer in time, too long a one, or none at all.
    Failed,
}

impl<C> Default for Watch<C> {
    fn default() -> Self {
        Self {
            connections: Connections::default(),
            asking: None,
            due: None,
            failures: 0,
            slow: false,
            own: Cell::new(Own::Allowed),
            rows: Rows::None,
        }
    }
}

impl<C: Clone + PartialEq> Watch<C> {
    /// A connection to the server can run commands now. The first one after `OpenOwn` counts as
    /// the answer to it, any other one as opened by a person.
    pub fn connected(&mut self, id: C) {
        if self.connections.find(&id).is_some() {
            return;
        }
        self.connections.add(id);
        let asked = self.own.get() == Own::Asked;
        self.own.set(if asked { Own::Used } else { Own::Allowed });
        if self.slow {
            self.due = None;
        }
    }

    pub fn gone(&mut self, id: C) {
        self.connections.remove(&id);
        if self.asking.as_ref() == Some(&id) {
            self.asking = None;
            self.due = None;
        }
        if self.connections.is_empty() {
            self.due = None;
            self.failures = 0;
            self.slow = false;
            self.rows.disconnect();
        }
        self.give_up_if_refused();
    }

    /// The poll is on its way.
    pub fn begun(&mut self, id: C, now: Instant) {
        if self.asking.is_none() && self.connections.find(&id).is_some() {
            self.asking = Some(id);
            self.due = Some(now + PAUSE);
        }
    }

    pub fn answered(&mut self, id: C, answer: Result<Found, PollFailure>, now: Instant) {
        if self.asking.as_ref() != Some(&id) {
            return;
        }
        self.asking = None;
        let Some(connection) = self.connections.find(&id) else {
            return;
        };
        connection.refused = None;
        match answer {
            Err(PollFailure::NoChannel) => {
                connection.refused = Some(now);
                self.due = None;
                self.give_up_if_refused();
                return;
            }
            Err(PollFailure::Failed)
            | Err(PollFailure::Problem(PollProblem::NotAllowed | PollProblem::Garbled)) => {
                connection.failures = connection.failures.saturating_add(1);
                self.failures = self.failures.saturating_add(1);
                self.slow = self.failures >= MAX_FAILURES;
                if self.slow {
                    self.rows.lose_data();
                }
            }
            Err(PollFailure::Problem(PollProblem::NoTmux | PollProblem::TooOld)) => {
                connection.failures = 0;
                self.failures = 0;
                self.slow = true;
                self.rows = Rows::None;
            }
            Ok(found) => {
                connection.failures = 0;
                self.failures = 0;
                self.slow = false;
                self.rows = Rows::Live(found.sessions);
            }
        }
        if self.slow {
            self.due = Some(now + LONG_PAUSE);
        }
    }

    /// The connection only for polls was not opened, or is not wanted any more. There is no
    /// other one before a person connects again.
    pub fn own_failed(&mut self) {
        self.own.set(Own::Used);
        self.give_up_if_refused();
    }

    /// What to do now. Ask again after every change.
    pub fn next(&self, now: Instant) -> Next<C> {
        if self.asking.is_some() || self.connections.is_empty() {
            return Next::Idle;
        }
        let (id, due) = match (self.connections.best(), self.own.get()) {
            (Some(id), _) => (id, self.due),
            (None, Own::Allowed) => {
                self.own.set(Own::Asked);
                return Next::OpenOwn;
            }
            (None, Own::Asked) => return Next::Idle,
            (None, Own::Used) => match self.connections.busy() {
                Some((id, last)) => (id, Some(last + LONG_PAUSE)),
                None => return Next::Idle,
            },
        };
        match due {
            Some(due) if due > now => Next::At(due),
            _ => Next::Poll(id.clone()),
        }
    }

    /// After a new connection the rows stay as they were until its first answer.
    pub fn state(&self) -> Rows {
        self.rows.clone()
    }

    /// All are busy, and no other connection will come without a person.
    fn give_up_if_refused(&mut self) {
        let busy = !self.connections.is_empty() && self.connections.best().is_none();
        if busy && self.own.get() == Own::Used {
            self.rows.lose_data();
        }
    }
}

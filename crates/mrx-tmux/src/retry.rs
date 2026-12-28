//! When a tab of a session connects again.

use std::time::{Duration, Instant};

/// Seconds. The last one stays.
const DELAYS: [u64; 5] = [1, 2, 5, 10, 30];
/// A connection that has lived so long begins with the shortest delay again.
const STABLE: Duration = Duration::from_secs(60);

/// The tries of one tab.
#[derive(Default)]
pub struct Retry {
    /// How many delays were used.
    used: usize,
    connected: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// The connection was lost, or there was none.
    Network,
    /// The login was refused or canceled, or the key of the server is not trusted. The same
    /// again would lock the address out.
    Login,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    At(Instant),
    /// Only a person begins again.
    Stop,
}

impl Retry {
    pub fn connected(&mut self, now: Instant) {
        self.connected = Some(now);
    }

    /// The connection has ended, or there was none.
    pub fn failed(&mut self, kind: Failure, now: Instant) -> Decision {
        self.ended(now);
        if kind == Failure::Login {
            return Decision::Stop;
        }
        let last = DELAYS.len() - 1;
        let delay = DELAYS[self.used.min(last)];
        self.used = (self.used + 1).min(last);
        Decision::At(now + Duration::from_secs(delay))
    }

    /// Call it at every end of a connection, also when no other one follows: the time after it
    /// does not count.
    pub fn ended(&mut self, now: Instant) {
        let since = self.connected.take();
        if since.is_some_and(|since| now.saturating_duration_since(since) >= STABLE) {
            self.used = 0;
        }
    }
}

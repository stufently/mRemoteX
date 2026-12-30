//! One report and what has happened since.

use std::time::{Duration, Instant};

use mrx_core::Agent;

use crate::{Raw, Source, Status};

/// Another hook can make the agent go on after its end.
const DONE_PAUSE: Duration = Duration::from_secs(5);
/// Codex tries again after an error, and it answers some of its questions itself.
const DOUBT_PAUSE: Duration = Duration::from_secs(10);
/// In a tab an agent tells at once that it goes on. If it does not, it may be gone.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);
const SILENCE_LIMIT: Duration = Duration::from_secs(30 * 60);
/// The server tells its time in whole seconds, and some stamps have no more either.
const CLOCK_STEP: Duration = Duration::from_secs(1);

/// A status and whether it is a guess.
pub(super) type View = (Status, bool);

pub(super) const MAYBE_WORKING: View = (Status::Working, true);

pub(super) struct Event {
    pub raw: Raw,
    /// When the poll has brought it, by the clock of this computer.
    pub came: Instant,
    /// Until then the former status is shown.
    pub pause_end: Option<Instant>,
    /// The first input after a question.
    pub answered: Option<Instant>,
    /// A person has seen this end.
    pub seen: bool,
}

impl Event {
    /// In a tab each report is a new one. A poll brings the same one again and again; the state
    /// counts, too, because a clock without nanoseconds gives two events one stamp.
    pub fn is_same(&self, raw: &Raw) -> bool {
        raw.source != Source::Tab
            && self.raw.source == raw.source
            && self.raw.stamp == raw.stamp
            && self.raw.status == raw.status
            && self.raw.maybe == raw.maybe
    }

    /// The agent asks, and nobody has typed anything since.
    pub fn waits(&self) -> bool {
        matches!(self.raw.status, Status::NeedsInput(_))
            && !self.raw.maybe
            && self.answered.is_none()
    }

    /// What the report means now, without its pause.
    pub fn view(&self, now: Instant) -> View {
        let passed = |since, limit| now.saturating_duration_since(since) >= limit;
        match (self.raw.status, self.raw.source, self.answered) {
            (Status::NeedsInput(_), Source::Hook, Some(_)) => MAYBE_WORKING,
            (Status::NeedsInput(_), Source::Tab, Some(at)) if passed(at, ANSWER_LIMIT) => {
                (Status::Unknown, false)
            }
            (Status::Working, Source::Tab, _) if passed(self.came, SILENCE_LIMIT) => MAYBE_WORKING,
            (Status::Done, ..) if self.seen => (Status::Idle, false),
            (status, ..) => (status, self.raw.maybe),
        }
    }

    /// When the view changes without a new report.
    pub fn next_change(&self) -> Option<Instant> {
        if self.pause_end.is_some() || self.raw.source != Source::Tab {
            return self.pause_end;
        }
        match self.raw.status {
            Status::NeedsInput(_) => Some(self.answered? + ANSWER_LIMIT),
            Status::Working => Some(self.came + SILENCE_LIMIT),
            _ => None,
        }
    }
}

/// Only for hooks: what an agent tells its terminal is so already.
pub(super) fn pause(agent: Agent, raw: &Raw) -> Duration {
    match raw.status {
        _ if raw.source != Source::Hook => Duration::ZERO,
        Status::Done => DONE_PAUSE,
        Status::NeedsInput(_) if raw.maybe => DOUBT_PAUSE,
        Status::Error if agent == Agent::Codex => DOUBT_PAUSE,
        _ => Duration::ZERO,
    }
}

/// How old a new event is. Both times are of the server, so it does not matter if its clock is
/// wrong. But it can jump between the event and the poll: the poll before did not have the event,
/// so it is not older than that one.
pub(super) struct Age {
    by_server: Duration,
    since_poll: Option<Duration>,
}

impl Age {
    /// `server_now` in seconds since 1970.
    pub fn new(raw: &Raw, server_now: u64, since_poll: Option<Duration>) -> Self {
        let now = u128::from(server_now) * 1_000_000_000;
        let nanos = raw
            .stamp
            .as_ref()
            .map_or(0, |stamp| now.saturating_sub(stamp.nanos()));
        Self {
            by_server: Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX)),
            since_poll,
        }
    }

    pub fn get(&self) -> Duration {
        self.since_poll
            .map_or(self.by_server, |since| self.by_server.min(since))
    }

    /// Whether the event is surely older than that. After a jump of the clock nothing is sure.
    pub fn is_surely_over(&self, other: Duration) -> bool {
        let possible = |since| self.by_server <= since + CLOCK_STEP;
        self.since_poll.is_some_and(possible) && other + CLOCK_STEP <= self.by_server
    }
}

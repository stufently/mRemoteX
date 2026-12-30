//! What is shown of the reports of one agent, and when. Time is only a number here.

mod answers;
mod clocks;
mod looking;
mod pauses;
mod tab;

use std::time::{Duration, Instant};

use mrx_agent::{Pane, Raw, Reason, Source, Stamp, Status};
use mrx_core::Agent;

/// The clock of the server at the beginning of a test.
const SERVER: u64 = 1_798_300_000;

const ASKS: Status = Status::NeedsInput(Some(Reason::Permission));
const MAYBE_WORKING: Option<(Status, bool)> = Some((Status::Working, true));

fn confirmed(status: Status) -> Option<(Status, bool)> {
    Some((status, false))
}

fn report(source: Source, status: Status) -> Raw {
    Raw {
        source,
        status,
        maybe: false,
        stamp: None,
        message: None,
    }
}

/// An event of a hook, by the clock of the server.
fn hook_at(status: Status, server: u64) -> Raw {
    Raw {
        stamp: Stamp::new(&format!("{server}000000000")),
        ..report(Source::Hook, status)
    }
}

/// An event of a hook, in seconds after the beginning.
fn hook(status: Status, at: u64) -> Raw {
    hook_at(status, SERVER + at)
}

fn maybe(raw: Raw) -> Raw {
    Raw { maybe: true, ..raw }
}

/// One pane. All times are seconds after the beginning of the test.
struct Stand {
    pane: Pane,
    start: Instant,
}

impl Stand {
    fn new(agent: Agent) -> Self {
        Self {
            pane: Pane::new(agent),
            start: Instant::now(),
        }
    }

    /// An agent that has been working since the beginning.
    fn working(agent: Agent) -> Self {
        let mut stand = Self::new(agent);
        stand.poll(0, hook(Status::Working, 0));
        stand
    }

    fn at(&self, at: u64) -> Instant {
        self.start + Duration::from_secs(at)
    }

    fn poll(&mut self, at: u64, raw: Raw) {
        self.pane.update(Some(raw), SERVER + at, self.at(at));
    }

    fn typed(&mut self, at: u64) {
        self.pane.typed(self.at(at));
    }

    fn look(&self, at: u64) -> Option<(Status, bool)> {
        let shown = self.pane.shown(self.at(at))?;
        Some((shown.status, shown.guess))
    }

    /// The seconds since the beginning.
    fn waiting(&self) -> Option<u64> {
        let since = self.pane.waiting_since()?;
        Some((since - self.start).as_secs())
    }

    /// The display changes by itself at that second, not before, and `next_change` says so.
    fn changes(&self, at: u64, before: Option<(Status, bool)>, after: Option<(Status, bool)>) {
        let next = self.pane.next_change();
        assert_eq!(next, Some(self.at(at)), "{before:?} {after:?}");
        let moment = Duration::from_nanos(1);
        let shown = self.pane.shown(self.at(at) - moment).unwrap();
        assert_eq!(Some((shown.status, shown.guess)), before, "before {at}");
        assert_eq!(self.look(at - 1), before, "a second before {at}");
        assert_eq!(self.look(at), after, "at {at}");
    }
}

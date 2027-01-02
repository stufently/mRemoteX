//! The load test: commands for the shell and measurements of a flood.

mod report;
mod traffic;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use report::{FloodReport, Notified, Report, Taskbar, Validity};
use traffic::Counts;
pub use traffic::{CountingSink, Traffic};

/// Fills the scrollback with lines of 119 digits.
pub const FILL_SCROLLBACK: &str = "for i in $(seq 10100); do printf '%0119d\\n' \"$i\"; done\r";
/// Prints without a pause for a minute, then the control line. Only the status 124
/// means that `timeout` ended a running program, so a missing one gives no control
/// line. The terminal shows the command too, so the command must not contain it.
pub const FLOOD: &str = "timeout 60 yes; test $? -eq 124 && echo flood-$((40+2))\r";
const FLOOD_TIME: Duration = Duration::from_secs(60);
/// A control line before this time does not come from a real flood. The clocks of
/// the two computers may differ a little.
const SHORTEST_FLOOD: Duration = Duration::from_secs(55);
/// The flood is over without its control line if it is late and nothing comes.
const SILENCE: Duration = Duration::from_secs(15);
/// Freed memory goes back to the system with a delay.
const SETTLE: Duration = Duration::from_secs(5);

/// One run of the flood in one tab.
pub struct Flood {
    tab: u64,
    traffic: Arc<Traffic>,
    started: Instant,
    memory_before: u64,
    memory_max: u64,
    /// When it ended and what had come by then.
    ended: Option<(Instant, Option<Counts>)>,
    memory_after: Option<u64>,
}

impl Flood {
    pub fn start(tab: u64, traffic: Arc<Traffic>, memory: u64, now: Instant) -> Self {
        traffic.start(now);
        Self {
            tab,
            traffic,
            started: now,
            memory_before: memory,
            memory_max: memory,
            ended: None,
            memory_after: None,
        }
    }

    /// The program is still printing.
    pub fn is_running(&self) -> bool {
        self.ended.is_none()
    }

    /// Takes a measurement. Call it once a second.
    pub fn tick(&mut self, memory: u64, now: Instant) {
        if let Some((ended, _)) = self.ended {
            if self.memory_after.is_none() && now.duration_since(ended) >= SETTLE {
                self.memory_after = Some(memory);
            }
            return;
        }
        self.memory_max = self.memory_max.max(memory);
        let late = now.duration_since(self.started) >= FLOOD_TIME;
        let over = self.traffic.counts().is_none_or(|counts| {
            counts.complete || late && now.duration_since(counts.last) >= SILENCE
        });
        if over {
            self.end(now);
        }
    }

    /// The tab has closed or its session has ended.
    pub fn tab_ended(&mut self, tab: u64, now: Instant) {
        if tab == self.tab && self.is_running() {
            self.end(now);
        }
    }

    fn end(&mut self, now: Instant) {
        let mut counts = self.traffic.stop();
        if let Some(counts) = counts.as_mut().filter(|counts| !counts.complete) {
            // It broke off in the middle of a pause.
            counts.pause(now);
        }
        self.ended = Some((now, counts));
    }

    pub fn report(&self) -> FloodReport {
        let counts = match self.ended {
            Some((_, counts)) => counts,
            None => self.traffic.counts(),
        };
        let complete = counts.filter(|counts| counts.complete);
        // The window looks only once a second, so the control line is more exact.
        let time = match (complete, self.ended) {
            (Some(counts), _) => counts.last.duration_since(self.started),
            (None, Some((ended, _))) => ended.duration_since(self.started),
            (None, None) => self.started.elapsed(),
        };
        FloodReport {
            validity: match (self.is_running(), complete) {
                (true, _) => Validity::NotYet,
                (false, None) => Validity::NoControlLine,
                (false, Some(_)) if time < SHORTEST_FLOOD => Validity::TooShort,
                (false, Some(counts)) if !counts.is_flood() => Validity::NotTheFlood,
                (false, Some(_)) => Validity::Valid,
            },
            running: self.is_running(),
            seconds: time.as_secs(),
            memory_before: self.memory_before,
            memory_max: self.memory_max,
            memory_after: self.memory_after,
            bytes: counts.map_or(0, |counts| counts.bytes),
            longest_pause: counts.map_or(Duration::ZERO, |counts| counts.longest_pause),
            control_line: complete.is_some(),
        }
    }
}

#[cfg(test)]
mod tests;

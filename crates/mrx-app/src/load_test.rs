//! The load test: commands for the shell and measurements of a flood.

mod report;

use std::sync::Arc;
use std::time::{Duration, Instant};

use mrx_ssh::{SessionEvent, SessionSink};
use parking_lot::Mutex;

use crate::terminal_view::ViewSink;

pub use report::{FloodReport, Report, Validity};

/// Fills the scrollback with lines of 119 digits.
pub const FILL_SCROLLBACK: &str = "for i in $(seq 10100); do printf '%0119d\\n' \"$i\"; done\r";
/// Prints without a pause for a minute, then the control line. Only the status 124
/// means that `timeout` ended a running program, so a missing one gives no control
/// line. The terminal shows the command too, so the command must not contain it.
pub const FLOOD: &str = "timeout 60 yes; test $? -eq 124 && echo flood-$((40+2))\r";
const CONTROL_LINE: &[u8] = b"flood-42";

/// What `yes` prints, as a terminal passes it on.
const YES_LINE: &[u8] = b"y\r\n";
/// Less of these lines is no flood. 140 kbit/s are enough for this in a minute.
const SMALLEST_FLOOD: u64 = 1024 * 1024;

const FLOOD_TIME: Duration = Duration::from_secs(60);
/// A control line before this time does not come from a real flood. The clocks of
/// the two computers may differ a little.
const SHORTEST_FLOOD: Duration = Duration::from_secs(55);
/// The flood is over without its control line if it is late and nothing comes.
const SILENCE: Duration = Duration::from_secs(15);
/// Freed memory goes back to the system with a delay.
const SETTLE: Duration = Duration::from_secs(5);

/// What came through one session since the flood began.
#[derive(Clone, Copy)]
struct Counts {
    bytes: u64,
    last: Instant,
    longest_pause: Duration,
    /// How many bytes of the control line this line has so far, and no others. More
    /// than it has: the line is another one.
    matched: usize,
    /// The control line has come, with its end.
    complete: bool,
    /// Whole lines of `yes`.
    yes_lines: u64,
    /// How many bytes of such a line were just seen. More than it has: the line is
    /// another one.
    in_line: usize,
}

impl Counts {
    /// Most of the output must come from `yes`. The rest is the command, the
    /// prompt and what other programs print.
    fn is_flood(&self) -> bool {
        let flood = self.yes_lines * YES_LINE.len() as u64;
        flood >= SMALLEST_FLOOD && flood * 2 >= self.bytes
    }

    fn count_line(&mut self, byte: u8) {
        if YES_LINE.get(self.in_line) == Some(&byte) {
            self.in_line += 1;
        } else {
            self.in_line = YES_LINE.len() + 1;
        }
        if byte == b'\n' {
            self.yes_lines += u64::from(self.in_line == YES_LINE.len());
            self.in_line = 0;
        }
    }

    /// Call it after `count_line` for the same byte.
    fn match_control_line(&mut self, byte: u8) {
        if matches!(byte, b'\r' | b'\n') {
            self.complete = self.matched == CONTROL_LINE.len();
            self.matched = 0;
        } else if CONTROL_LINE.get(self.matched) == Some(&byte) {
            self.matched += 1;
        } else if self.matched > 0 || self.in_line != 1 {
            // Not after a single "y": `timeout` often stops `yes` in the middle of a
            // line, and then the control line follows on the same one.
            self.matched = CONTROL_LINE.len() + 1;
        }
    }

    fn pause(&mut self, now: Instant) {
        self.longest_pause = self.longest_pause.max(now.duration_since(self.last));
        self.last = now;
    }
}

/// Counts the output of one session while a flood runs.
#[derive(Default)]
pub struct Traffic(Mutex<Option<Counts>>);

impl Traffic {
    fn start(&self, now: Instant) {
        *self.0.lock() = Some(Counts {
            bytes: 0,
            last: now,
            longest_pause: Duration::ZERO,
            matched: 0,
            complete: false,
            yes_lines: 0,
            in_line: 0,
        });
    }

    fn record(&self, bytes: &[u8], now: Instant) {
        let mut counts = self.0.lock();
        let Some(counts) = counts.as_mut().filter(|counts| !counts.complete) else {
            return;
        };
        counts.bytes += bytes.len() as u64;
        counts.pause(now);
        for byte in bytes {
            counts.count_line(*byte);
            counts.match_control_line(*byte);
            if counts.complete {
                return;
            }
        }
    }

    fn counts(&self) -> Option<Counts> {
        *self.0.lock()
    }

    fn stop(&self) -> Option<Counts> {
        self.0.lock().take()
    }
}

/// Passes everything on to the terminal and counts the output.
pub struct CountingSink {
    pub view: ViewSink,
    pub traffic: Arc<Traffic>,
}

impl SessionSink for CountingSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let reply = self.view.on_output(bytes);
        // Afterwards: only what the terminal has taken counts.
        self.traffic.record(bytes, Instant::now());
        reply
    }

    fn on_event(&mut self, event: SessionEvent) {
        self.view.on_event(event);
    }
}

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

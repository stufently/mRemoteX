//! What comes through a session while a flood runs.

use std::sync::Arc;
use std::time::{Duration, Instant};

use mrx_local::{LocalEnd, LocalSink};
use mrx_ssh::{SessionEvent, SessionSink};
use parking_lot::Mutex;

use crate::terminal_view::ViewSink;

/// The last line of a flood that has run for its whole time.
const CONTROL_LINE: &[u8] = b"flood-42";

/// What `yes` prints, as a terminal passes it on.
const YES_LINE: &[u8] = b"y\r\n";
/// Less of these lines is no flood. 140 kbit/s are enough for this in a minute.
const SMALLEST_FLOOD: u64 = 1024 * 1024;

/// What came through one session since the flood began.
#[derive(Clone, Copy)]
pub(super) struct Counts {
    pub(super) bytes: u64,
    pub(super) last: Instant,
    pub(super) longest_pause: Duration,
    /// How many bytes of the control line this line has so far, and no others. More
    /// than it has: the line is another one.
    matched: usize,
    /// The control line has come, with its end.
    pub(super) complete: bool,
    /// Whole lines of `yes`.
    yes_lines: u64,
    /// How many bytes of such a line were just seen. More than it has: the line is
    /// another one.
    in_line: usize,
}

impl Counts {
    /// Most of the output must come from `yes`. The rest is the command, the
    /// prompt and what other programs print.
    pub(super) fn is_flood(&self) -> bool {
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

    pub(super) fn pause(&mut self, now: Instant) {
        self.longest_pause = self.longest_pause.max(now.duration_since(self.last));
        self.last = now;
    }
}

/// Counts the output of one session while a flood runs.
#[derive(Default)]
pub struct Traffic(Mutex<Option<Counts>>);

impl Traffic {
    pub(super) fn start(&self, now: Instant) {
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

    pub(super) fn record(&self, bytes: &[u8], now: Instant) {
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

    pub(super) fn counts(&self) -> Option<Counts> {
        *self.0.lock()
    }

    pub(super) fn stop(&self) -> Option<Counts> {
        self.0.lock().take()
    }
}

/// Passes everything on to the terminal and counts the output. `E` is what the session
/// tells the window.
pub struct CountingSink<E> {
    pub view: ViewSink<E>,
    pub traffic: Arc<Traffic>,
}

impl SessionSink for CountingSink<SessionEvent> {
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

impl LocalSink for CountingSink<LocalEnd> {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let reply = self.view.on_output(bytes);
        self.traffic.record(bytes, Instant::now());
        reply
    }

    fn on_end(&mut self, end: LocalEnd) {
        self.view.on_end(end);
    }
}

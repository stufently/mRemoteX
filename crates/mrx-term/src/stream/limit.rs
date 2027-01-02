//! The limits, byte by byte.

use super::characters::{self, mark_len};
use super::state::State;
use super::taken::Fits;
use super::{MAX_OSC_LEN, Parsed, StreamFilter};

/// Most combining marks in one cell. No writing needs more.
const MAX_MARKS: usize = 16;

impl StreamFilter {
    /// Passes everything on, except the part of an OSC string above the limit and
    /// the marks that no longer fit into their cell.
    ///
    /// A REP longer than the screen is cut to the screen, and one that exceeds the
    /// limit for the chunk is dropped. So is a REP of a zero-width character: it
    /// would pile up thousands of them in one cell, which takes memory. Only then
    /// can the picture and the cursor differ from what the parser alone would make.
    ///
    /// A line has at most as many tab stops as columns, so a CBT for more of them is
    /// cut to that without a difference.
    ///
    /// Of the strings in `taken.rs` the parser gets only the beginning and the end.
    pub(super) fn limit(&mut self, bytes: &[u8], output: &mut impl Parsed) {
        let (mut start, mut next) = (0, 0);
        while let Some(i) = self.next_byte(bytes, next) {
            let byte = bytes[i];
            next = i + 1;
            // An ESC ends a string only together with this byte.
            match self.ending.take() {
                Some(taken) if byte == b'\\' => self.finish(taken, b"\x1b\\", output),
                Some(taken) => self.forget(taken, true, output),
                None => {}
            }
            self.state = match (self.state, byte) {
                (State::Taken(taken), 0x1b) => {
                    self.ending = Some(taken);
                    State::Escape
                }
                (State::Taken(taken), 0x07) => {
                    self.finish(taken, b"\x07", output);
                    State::Other
                }
                // What is cut off does not count.
                (State::Taken(taken), 0x18 | 0x1a) => {
                    self.forget(taken, false, output);
                    State::Other
                }
                (State::Taken(taken), _) => {
                    self.keep(taken, byte);
                    start = i + 1;
                    State::Taken(taken)
                }
                (_, 0x1b) => State::Escape,
                (State::Other, 0xc0..) => {
                    if let Some(len) = mark_len(&bytes[i..]) {
                        // The terminal must have everything before the mark.
                        self.pass(&bytes[start..i], output);
                        start = i;
                        if output.marks() >= MAX_MARKS {
                            start += len;
                        }
                    }
                    State::Other
                }
                (State::Other, _) | (_, 0x18 | 0x1a) => State::Other,
                (State::Escape, b']') => State::Osc {
                    len: 0,
                    fits: self.takes(),
                },
                // A full reset.
                (State::Escape, b'c') => {
                    self.reports.reset();
                    State::Other
                }
                (State::Escape, b'[') => State::Csi {
                    count: 0,
                    done: false,
                },
                (State::Csi { count, done: false }, b'0'..=b'9') => State::Csi {
                    count: count
                        .saturating_mul(10)
                        .saturating_add((byte - b'0').into()),
                    done: false,
                },
                (State::Csi { count, .. }, b'0'..=b';') => State::Csi { count, done: true },
                (State::Csi { count, .. }, b'b') => {
                    let count = usize::from(count.max(1));
                    let limited = count.min(self.screen);
                    self.pass(&bytes[start..i], output);
                    start = i;
                    // The parser is inside the sequence. ESC starts a new one, CAN
                    // only aborts it.
                    if self.seen.zero_width() || limited > self.repeats {
                        self.pass(b"\x18", output);
                        start = i + 1;
                    } else {
                        self.repeats -= limited;
                        if limited < count {
                            self.pass(format!("\x1b[{limited}b").as_bytes(), output);
                            start = i + 1;
                        }
                    }
                    State::Other
                }
                (State::Csi { count, .. }, b'Z') => {
                    if usize::from(count) > self.columns {
                        self.pass(&bytes[start..i], output);
                        self.pass(format!("\x1b[{}Z", self.columns).as_bytes(), output);
                        start = i + 1;
                    }
                    State::Other
                }
                (State::Csi { .. }, b' '..=b'~') => State::Other,
                // vte executes control characters here and stays in the sequence.
                (state @ (State::Escape | State::Csi { .. }), 0x00..=0x1f | 0x7f..) => state,
                (State::Escape, _) | (State::Osc { .. }, 0x07) => State::Other,
                // The parser leaves them out, so they must not hide how the string begins.
                (state @ State::Osc { fits, .. }, 0x00..=0x1f) if fits.is_any() => {
                    self.pass(&bytes[start..i], output);
                    start = i + 1;
                    state
                }
                (State::Osc { len, fits }, _) if fits.after(len, byte).is_any() => {
                    let fits = fits.after(len, byte);
                    let len = len + 1;
                    match fits.whole(len) {
                        Some(taken) => {
                            self.pass(&bytes[start..=i], output);
                            start = i + 1;
                            self.begin(taken);
                            State::Taken(taken)
                        }
                        None => State::Osc { len, fits },
                    }
                }
                // A letter cut in two would make the whole title invalid.
                (State::Osc { len, .. }, _) if len + characters::len(byte) <= MAX_OSC_LEN => {
                    State::Osc {
                        len: len + 1,
                        fits: Fits::NONE,
                    }
                }
                (State::Osc { .. }, _) => {
                    if start < i {
                        self.pass(&bytes[start..i], output);
                    }
                    start = i + 1;
                    State::Osc {
                        len: MAX_OSC_LEN,
                        fits: Fits::NONE,
                    }
                }
            };
        }
        if start < bytes.len() {
            self.pass(&bytes[start..], output);
        }
    }

    /// The place of the next byte that can matter. Most output is text, and outside of sequences
    /// only an ESC and the first byte of a character that can be a mark do. 0xd0 and 0xd1 begin
    /// U+0400 to U+047F: Cyrillic letters, none of them a mark.
    fn next_byte(&self, bytes: &[u8], from: usize) -> Option<usize> {
        let rest = bytes.get(from..)?;
        let matters = |byte: &u8| matches!(byte, 0x1b | 0xc0..=0xcf | 0xd2..);
        let skipped = match self.state {
            State::Other => rest.iter().position(matters)?,
            _ => 0,
        };
        (skipped < rest.len()).then_some(from + skipped)
    }
}

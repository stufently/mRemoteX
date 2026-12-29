//! The limits, byte by byte.

use super::characters::{self, mark_len};
use super::state::State;
use super::{MAX_OSC_LEN, Parsed, StreamFilter};

/// Most combining marks in one cell. No writing needs more.
const MAX_MARKS: usize = 16;

/// How the OSC string begins that writes to the clipboard.
const OSC_52: &[u8] = b"52;";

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
    /// Of a text for the clipboard the parser gets only the beginning and the end, which mean
    /// nothing to it.
    pub(super) fn limit(&mut self, bytes: &[u8], output: &mut impl Parsed) {
        let mut start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            self.osc52.after_escape(byte);
            self.state = match (self.state, byte) {
                (State::Osc52, 0x1b) => {
                    self.osc52.escape();
                    State::Escape
                }
                (State::Osc52, 0x07) => {
                    self.osc52.finish();
                    State::Other
                }
                // What is cut off is not copied.
                (State::Osc52, 0x18 | 0x1a) => {
                    self.osc52.forget();
                    State::Other
                }
                (State::Osc52, _) => {
                    self.osc52.push(byte);
                    start = i + 1;
                    State::Osc52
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
                    is_52: self.osc52.is_on(),
                },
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
                    if self.last_printed.zero_width || limited > self.repeats {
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
                (State::Osc { len, is_52: true }, _) if OSC_52.get(len) == Some(&byte) => {
                    if len + 1 < OSC_52.len() {
                        State::Osc {
                            len: len + 1,
                            is_52: true,
                        }
                    } else {
                        self.pass(&bytes[start..=i], output);
                        start = i + 1;
                        self.osc52.begin();
                        State::Osc52
                    }
                }
                // A letter cut in two would make the whole title invalid.
                (State::Osc { len, .. }, _) if len + characters::len(byte) <= MAX_OSC_LEN => {
                    State::Osc {
                        len: len + 1,
                        is_52: false,
                    }
                }
                (State::Osc { .. }, _) => {
                    if start < i {
                        self.pass(&bytes[start..i], output);
                    }
                    start = i + 1;
                    State::Osc {
                        len: MAX_OSC_LEN,
                        is_52: false,
                    }
                }
            };
        }
        if start < bytes.len() {
            self.pass(&bytes[start..], output);
        }
    }
}

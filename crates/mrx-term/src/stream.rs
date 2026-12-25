//! Prepares raw server output for the parser.
//!
//! This is not a parser. It works around five properties of vte 0.15 and of
//! alacritty_terminal:
//!
//! - after a character split between two calls, vte can lose the character that
//!   follows it, so the parser must only see complete characters;
//! - vte collects an OSC string of any length in memory;
//! - vte runs REP ("repeat the last character", `CSI n b`) up to 65535 times,
//!   so a few KB of output could hold the terminal for seconds;
//! - alacritty_terminal keeps any number of combining marks in one cell;
//! - CBT ("back n tab stops", `CSI n Z`) looks through the line n times, even if
//!   there are no tab stops. CHT (`CSI n I`) stops at the end of the line.

mod characters;
mod state;

use alacritty_terminal::vte::Parser;

use characters::{mark_len, partial_suffix_len};
pub(crate) use state::Parsed;
use state::{LastPrinted, State};

/// Longest OSC string (title, hyperlink, colors) passed on, in bytes.
pub(crate) const MAX_OSC_LEN: usize = 4096;

/// Most combining marks in one cell. No writing needs more.
const MAX_MARKS: usize = 16;

/// Most repeats of characters in one chunk of output: this many, or this many
/// screens if that is more.
const REPEATS: usize = 100_000;
const REPEATED_SCREENS: usize = 8;

pub(crate) struct StreamFilter {
    state: State,
    /// Sees what the terminal's parser sees. That one keeps the character private.
    parser: Parser,
    last_printed: LastPrinted,
    /// Number of cells in the grid.
    screen: usize,
    columns: usize,
    /// How many repeats the current chunk may still make.
    repeats: usize,
    /// Start of a character whose end has not arrived yet.
    partial: [u8; 4],
    partial_len: usize,
}

impl StreamFilter {
    pub(crate) fn new() -> Self {
        Self {
            state: State::Other,
            parser: Parser::new(),
            last_printed: LastPrinted { zero_width: false },
            screen: 0,
            columns: 0,
            repeats: 0,
            partial: [0; 4],
            partial_len: 0,
        }
    }

    /// Passes `bytes` to `output` in pieces that never end inside a character.
    /// The grid has `columns` and `lines`.
    pub(crate) fn push(
        &mut self,
        mut bytes: &[u8],
        (columns, lines): (usize, usize),
        output: &mut impl Parsed,
    ) {
        let screen = columns * lines;
        self.screen = screen;
        self.columns = columns;
        self.repeats = REPEATS.max(REPEATED_SCREENS * screen);
        while self.partial_len > 0 {
            let Some((&byte, rest)) = bytes.split_first() else {
                return;
            };
            self.partial[self.partial_len] = byte;
            let candidate = self.partial;
            let candidate = &candidate[..=self.partial_len];
            match std::str::from_utf8(candidate) {
                Ok(_) => {
                    self.partial_len = 0;
                    bytes = rest;
                    self.limit(candidate, output);
                }
                Err(error) if error.error_len().is_none() => {
                    self.partial_len += 1;
                    bytes = rest;
                }
                Err(_) => {
                    // The character will never be complete. `byte` starts something new.
                    self.partial_len = 0;
                    self.limit("\u{fffd}".as_bytes(), output);
                }
            }
        }

        let (complete, partial) = bytes.split_at(bytes.len() - partial_suffix_len(bytes));
        self.limit(complete, output);
        self.partial[..partial.len()].copy_from_slice(partial);
        self.partial_len = partial.len();
    }

    fn pass(&mut self, piece: &[u8], output: &mut impl Parsed) {
        self.parser.advance(&mut self.last_printed, piece);
        output.advance(piece);
    }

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
    fn limit(&mut self, bytes: &[u8], output: &mut impl Parsed) {
        let mut start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            self.state = match (self.state, byte) {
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
                (State::Escape, b']') => State::Osc(0),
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
                (State::Escape, _) | (State::Osc(_), 0x07) => State::Other,
                // A letter cut in two would make the whole title invalid.
                (State::Osc(len), _) if len + characters::len(byte) <= MAX_OSC_LEN => {
                    State::Osc(len + 1)
                }
                (State::Osc(_), _) => {
                    if start < i {
                        self.pass(&bytes[start..i], output);
                    }
                    start = i + 1;
                    State::Osc(MAX_OSC_LEN)
                }
            };
        }
        if start < bytes.len() {
            self.pass(&bytes[start..], output);
        }
    }
}

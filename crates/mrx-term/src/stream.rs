//! Prepares raw server output for the parser.
//!
//! This is not a parser. It works around four properties of vte 0.15 and of
//! alacritty_terminal:
//!
//! - after a character split between two calls, vte can lose the character that
//!   follows it, so the parser must only see complete characters;
//! - vte collects an OSC string of any length in memory;
//! - vte runs REP ("repeat the last character", `CSI n b`) up to 65535 times,
//!   so a few KB of output could hold the terminal for seconds;
//! - CBT ("back n tab stops", `CSI n Z`) looks through the line n times, even if
//!   there are no tab stops. CHT (`CSI n I`) stops at the end of the line.

use alacritty_terminal::vte::{Parser, Perform};
use unicode_width::UnicodeWidthChar;

/// Longest OSC string (title, hyperlink, colors) passed on, in bytes.
pub(crate) const MAX_OSC_LEN: usize = 4096;

/// Most repeats of characters in one chunk of output: this many, or this many
/// screens if that is more.
const REPEATS: usize = 100_000;
const REPEATED_SCREENS: usize = 8;

/// Where the parser is, as far as the limits need to know.
#[derive(Clone, Copy)]
enum State {
    Other,
    Escape,
    /// Inside a control sequence without private markers and intermediates.
    Csi {
        /// The first parameter so far.
        count: u16,
        /// It has ended.
        done: bool,
    },
    /// Inside an OSC string that already has this many bytes.
    Osc(usize),
}

/// Whether the last printed character, which REP repeats, is a combining mark or
/// another character without a width.
struct LastPrinted {
    zero_width: bool,
}

impl Perform for LastPrinted {
    fn print(&mut self, c: char) {
        self.zero_width = c.width() == Some(0);
    }
}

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

    /// Passes `bytes` to `emit` in pieces that never end inside a character.
    /// The grid has `columns` and `lines`.
    pub(crate) fn push(
        &mut self,
        mut bytes: &[u8],
        (columns, lines): (usize, usize),
        mut emit: impl FnMut(&[u8]),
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
                    self.limit(candidate, &mut emit);
                }
                Err(error) if error.error_len().is_none() => {
                    self.partial_len += 1;
                    bytes = rest;
                }
                Err(_) => {
                    // The character will never be complete. `byte` starts something new.
                    self.partial_len = 0;
                    self.limit("\u{fffd}".as_bytes(), &mut emit);
                }
            }
        }

        let (complete, partial) = bytes.split_at(bytes.len() - partial_suffix_len(bytes));
        self.limit(complete, &mut emit);
        self.partial[..partial.len()].copy_from_slice(partial);
        self.partial_len = partial.len();
    }

    fn pass(&mut self, piece: &[u8], emit: &mut impl FnMut(&[u8])) {
        self.parser.advance(&mut self.last_printed, piece);
        emit(piece);
    }

    /// Passes everything on, except the part of an OSC string above the limit.
    ///
    /// A REP longer than the screen is cut to the screen, and one that exceeds the
    /// limit for the chunk is dropped. So is a REP of a zero-width character: it
    /// would pile up thousands of them in one cell, which takes memory. Only then
    /// can the picture and the cursor differ from what the parser alone would make.
    ///
    /// A line has at most as many tab stops as columns, so a CBT for more of them is
    /// cut to that without a difference.
    fn limit(&mut self, bytes: &[u8], emit: &mut impl FnMut(&[u8])) {
        let mut start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            self.state = match (self.state, byte) {
                (_, 0x1b) => State::Escape,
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
                    self.pass(&bytes[start..i], emit);
                    start = i;
                    // The parser is inside the sequence. ESC starts a new one, CAN
                    // only aborts it.
                    if self.last_printed.zero_width || limited > self.repeats {
                        self.pass(b"\x18", emit);
                        start = i + 1;
                    } else {
                        self.repeats -= limited;
                        if limited < count {
                            self.pass(format!("\x1b[{limited}b").as_bytes(), emit);
                            start = i + 1;
                        }
                    }
                    State::Other
                }
                (State::Csi { count, .. }, b'Z') => {
                    if usize::from(count) > self.columns {
                        self.pass(&bytes[start..i], emit);
                        self.pass(format!("\x1b[{}Z", self.columns).as_bytes(), emit);
                        start = i + 1;
                    }
                    State::Other
                }
                (State::Csi { .. }, b' '..=b'~') => State::Other,
                // vte executes control characters here and stays in the sequence.
                (state @ (State::Escape | State::Csi { .. }), 0x00..=0x1f | 0x7f..) => state,
                (State::Escape, _) | (State::Osc(_), 0x07) => State::Other,
                (State::Osc(len), _) if len < MAX_OSC_LEN => State::Osc(len + 1),
                (State::Osc(len), _) => {
                    if start < i {
                        self.pass(&bytes[start..i], emit);
                    }
                    start = i + 1;
                    State::Osc(len)
                }
            };
        }
        if start < bytes.len() {
            self.pass(&bytes[start..], emit);
        }
    }
}

/// Length of an unfinished but so far valid character at the end of `bytes`.
fn partial_suffix_len(bytes: &[u8]) -> usize {
    for len in 1..=bytes.len().min(3) {
        let suffix = &bytes[bytes.len() - len..];
        // Go back over continuation bytes to the byte that starts the character.
        if suffix[0] & 0b1100_0000 == 0b1000_0000 {
            continue;
        }
        return match std::str::from_utf8(suffix) {
            Err(error) if error.valid_up_to() == 0 && error.error_len().is_none() => len,
            _ => 0,
        };
    }
    0
}

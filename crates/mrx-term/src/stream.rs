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
mod limit;
mod messages;
mod osc52;
mod osc8;
mod programs;
mod state;
mod taken;

use alacritty_terminal::vte::Parser;
use mrx_agent::program::ProgramEvent;

use characters::partial_suffix_len;
pub use messages::Message;
use messages::Messages;
use osc8::Osc8;
pub use osc52::Copied;
use osc52::Osc52;
pub use programs::Programs;
use programs::Reports;
pub(crate) use state::Parsed;
use state::{Seen, State};
use taken::Taken;

/// Longest OSC string (title, colors) passed on, in bytes. A longer link is not passed on at all:
/// see `osc8`. Neither is a text for the clipboard, which `osc52` keeps, nor the reports and the
/// messages of programs: see `taken`.
pub(crate) const MAX_OSC_LEN: usize = 4096;

/// What a session may do besides drawing. By default nothing.
#[derive(Clone, Copy, Default, Debug)]
pub struct Offers {
    /// `take_copied` gives the text that the server wants on the clipboard.
    pub clipboard: bool,
    /// `take_programs` gives what programs say about themselves.
    pub programs: Programs,
    /// `take_message` gives what programs tell the person at the terminal.
    pub messages: bool,
}

/// Most repeats of characters in one chunk of output: this many, or this many
/// screens if that is more.
const REPEATS: usize = 100_000;
const REPEATED_SCREENS: usize = 8;

pub(crate) struct StreamFilter {
    state: State,
    /// Sees what the terminal's parser sees. That one keeps the character private.
    parser: Parser,
    seen: Seen,
    /// Number of cells in the grid.
    screen: usize,
    columns: usize,
    /// How many repeats the current chunk may still make.
    repeats: usize,
    osc52: Osc52,
    osc8: Osc8,
    reports: Reports,
    messages: Messages,
    /// The last byte was an ESC, which can end this string.
    ending: Option<Taken>,
    /// Start of a character whose end has not arrived yet.
    partial: [u8; 4],
    partial_len: usize,
}

impl StreamFilter {
    pub(crate) fn new(offers: Offers) -> Self {
        Self {
            state: State::Other,
            parser: Parser::new(),
            seen: Seen::default(),
            screen: 0,
            columns: 0,
            repeats: 0,
            osc52: Osc52::new(offers.clipboard),
            osc8: Osc8::default(),
            reports: Reports::new(offers.programs),
            messages: Messages::new(offers.messages),
            ending: None,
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

    /// The last text for the clipboard since the last call.
    pub(crate) fn take_copied(&mut self) -> Option<Copied> {
        self.osc52.take()
    }

    /// What programs have said since the last call.
    pub(crate) fn take_programs(&mut self) -> Vec<ProgramEvent> {
        self.reports.take()
    }

    /// The last message since the last call.
    pub(crate) fn take_message(&mut self) -> Option<Message> {
        self.messages.take()
    }

    /// What nobody has taken yet is gone.
    pub(crate) fn set_programs(&mut self, programs: Programs) {
        self.reports = Reports::new(programs);
    }

    fn pass(&mut self, piece: &[u8], output: &mut impl Parsed) {
        self.parser.advance(&mut self.seen, piece);
        output.advance(piece);
        // A report ends the piece before it, so the two stay in their order.
        if std::mem::take(&mut self.seen.leaves_screen) {
            self.reports.leave_screen();
        }
    }
}

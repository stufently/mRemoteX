//! What the filter knows about the parser and the terminal behind it.

use alacritty_terminal::vte::{Params, Perform};
use unicode_width::UnicodeWidthChar;

use super::taken::{Fits, Taken};

/// The terminal behind the filter.
pub(crate) trait Parsed {
    fn advance(&mut self, piece: &[u8]);
    /// How many marks the cell has that would get the next one.
    fn marks(&self) -> usize;
    /// An answer of the filter itself, after those to everything before.
    fn reply(&mut self, answer: &'static str);
}

/// Where the parser is, as far as the limits need to know.
#[derive(Clone, Copy)]
pub(super) enum State {
    Other,
    Escape,
    /// Inside a control sequence without private markers and intermediates.
    Csi {
        /// The first parameter so far.
        count: u16,
        /// It has ended.
        done: bool,
    },
    /// Inside an OSC string.
    Osc {
        /// How many bytes it already has.
        len: usize,
        /// What it can be by its beginning.
        fits: Fits,
    },
    /// Inside a string that does not go to the parser.
    Taken(Taken),
}

/// What the terminal does not tell of the output that it gets.
#[derive(Default)]
pub(super) struct Seen {
    /// The last printed character, which REP repeats.
    last: char,
    /// A program has left the alternate screen, also if the terminal was on the ordinary one: an
    /// editor that ran inside of the program has left it before.
    pub(super) leaves_screen: bool,
}

/// The alternate screen, as programs in the whole window use it.
const ALTERNATE_SCREEN: u16 = 1049;

impl Seen {
    /// Whether REP would repeat a combining mark or another character without a width. Looked up
    /// only then: most characters are never repeated.
    pub(super) fn zero_width(&self) -> bool {
        self.last.width() == Some(0)
    }
}

impl Perform for Seen {
    fn print(&mut self, c: char) {
        self.last = c;
    }

    fn csi_dispatch(&mut self, params: &Params, marks: &[u8], ignore: bool, action: char) {
        if (marks, ignore, action) == (b"?", false, 'l') {
            self.leaves_screen |= params.iter().any(|param| param == [ALTERNATE_SCREEN]);
        }
    }
}

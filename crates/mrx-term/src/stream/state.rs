//! What the filter knows about the parser and the terminal behind it.

use alacritty_terminal::vte::Perform;
use unicode_width::UnicodeWidthChar;

use super::taken::{Fits, Taken};

/// The terminal behind the filter.
pub(crate) trait Parsed {
    fn advance(&mut self, piece: &[u8]);
    /// How many marks the cell has that would get the next one.
    fn marks(&self) -> usize;
    /// Whether it shows the alternate screen, as programs in the whole window use it.
    fn is_alternate(&self) -> bool;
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

/// Whether the last printed character, which REP repeats, is a combining mark or
/// another character without a width.
pub(super) struct LastPrinted {
    pub(super) zero_width: bool,
}

impl Perform for LastPrinted {
    fn print(&mut self, c: char) {
        self.zero_width = c.width() == Some(0);
    }
}

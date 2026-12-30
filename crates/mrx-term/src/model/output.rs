//! The way of the output into the terminal.

use alacritty_terminal::Term;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::Processor;

use super::events::{Listener, NoSyncBuffering, Reply};
use crate::stream::Parsed;

pub(super) struct Output<'a> {
    pub(super) term: &'a mut Term<Listener>,
    pub(super) parser: &'a mut Processor<NoSyncBuffering>,
    pub(super) listener: &'a Listener,
}

impl Parsed for Output<'_> {
    fn advance(&mut self, piece: &[u8]) {
        self.parser.advance(self.term, piece);
    }

    /// Finds the cell in the same way as the terminal does.
    fn marks(&self) -> usize {
        let grid = self.term.grid();
        let mut point = grid.cursor.point;
        if !grid.cursor.input_needs_wrap {
            point.column.0 = point.column.saturating_sub(1);
        }
        if grid[point].flags.contains(Flags::WIDE_CHAR_SPACER) {
            point.column.0 = point.column.saturating_sub(1);
        }
        grid[point].zerowidth().map_or(0, <[char]>::len)
    }

    fn is_alternate(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    fn reply(&mut self, answer: &'static str) {
        self.listener.events().reply(Reply::Text(answer.to_owned()));
    }
}

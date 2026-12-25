//! Memory that resizing leaves behind.

use std::mem;

use alacritty_terminal::grid::Grid;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Cell;

use super::TerminalModel;

/// What resizes have left in memory.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Unused {
    #[default]
    Nothing,
    /// Lines in reserve.
    Lines,
    /// Also room for more cells in the rows, after another width.
    LinesAndCells,
}

impl TerminalModel {
    /// Frees the memory that `resize` leaves behind: the history can take twice as
    /// much after one more column. Call it when the size stays: it takes longer than
    /// the resize itself. `false` means that there was nothing to free.
    ///
    /// `Term` gives access only to the visible screen, so this switches to the other
    /// one and back. What the switch changes is put aside.
    pub fn free_unused(&mut self) -> bool {
        let new_width = match mem::take(&mut self.unused) {
            Unused::Nothing => return false,
            Unused::Lines => false,
            Unused::LinesAndCells => true,
        };
        let term = &mut self.term;
        let selection = term.selection.take();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            let mut alternate = mem::replace(term.grid_mut(), Grid::new(1, 1, 0));
            free_unused(&mut alternate, new_width);
            term.swap_alt();
            free_unused(term.grid_mut(), new_width);
            // The main screen saves its cursor here, as when a program opens the
            // alternate one.
            term.swap_alt();
            *term.grid_mut() = alternate;
        } else {
            free_unused(term.grid_mut(), new_width);
            let saved_cursor = term.grid().saved_cursor.clone();
            // Clears the alternate screen. A program that opens it does the same.
            term.swap_alt();
            free_unused(term.grid_mut(), new_width);
            term.swap_alt();
            term.grid_mut().saved_cursor = saved_cursor;
        }
        term.selection = selection;
        true
    }
}

fn free_unused(grid: &mut Grid<Cell>, new_width: bool) {
    // More height can add a thousand lines in reserve, also to the alternate screen.
    grid.truncate();
    if new_width {
        // Longer and rewrapped rows have room for more cells than they need, shorter
        // ones for as many as before. A copy has none. Not row by row: every new row
        // would take the place of an old one that is almost twice as long, and the
        // system would get nothing back.
        *grid = grid.clone();
    }
}

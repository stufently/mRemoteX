//! The web link under the pointer. Text and address come from the server, and either can lie: what
//! is not certain is a `Doubt` for the person or no link at all.

mod address;
mod bare;
mod claim;
mod evidence;
mod follow;
mod joined;
mod marked;
mod written;

use alacritty_terminal::Term;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;

use crate::model::{GridSize, TerminalModel};
use crate::screen::{shows_space, used_columns};
pub use address::WebAddress;

/// Cells that only make place for a wide character have a space, which is no part of the text.
const EMPTY: Flags = Flags::WIDE_CHAR_SPACER.union(Flags::LEADING_WIDE_CHAR_SPACER);

/// There is no `Debug`: an address can have a secret in it.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    pub address: WebAddress,
    /// Ask before it is opened.
    pub doubt: Option<Doubt>,
    /// The visible cells of it: a row, the first and the last column. A row can have several.
    pub cells: Vec<(u16, u16, u16)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Doubt {
    /// The text ends where the program had no more space, or at a sign that is in no address here, so
    /// the address may go on.
    MayBeCut,
    /// The text looks like an address of another host.
    OtherText,
    /// The rows that it was put together from may not belong together.
    Joined,
    /// The text has no `https://`, so it may be the name of a file.
    NoScheme,
}

impl Link {
    pub fn has_cell(&self, row: u16, column: u16) -> bool {
        let mut cells = self.cells.iter();
        cells.any(|(at, first, last)| *at == row && (*first..=*last).contains(&column))
    }
}

impl TerminalModel {
    /// The cell is counted from the corner of the visible part.
    pub fn link_at(&self, row: u16, column: u16) -> Option<Link> {
        let size = self.size();
        if row >= size.rows || column >= size.cols {
            return None;
        }
        let line = Line(i32::from(row) - self.scrolled_lines() as i32);
        let mut point = Point::new(line, Column(column.into()));
        let cells = &self.term.grid()[line][..];
        if shows_space(cells, point.column.0) {
            return None;
        }
        if cells[point.column.0]
            .flags
            .contains(Flags::WIDE_CHAR_SPACER)
        {
            point.column -= 1;
        }
        let mut link = match cells[point.column.0].hyperlink() {
            // Its text is not looked at: the program has said where this goes.
            Some(target) => marked::link(&self.term, size, &target),
            None => written::link(&self.term, size, point),
        }?;
        self.leave_drawn(&mut link.cells);
        link.has_cell(row, column).then_some(link)
    }

    /// Leaves out the empty cells at the end of the line, as `Screen` does: a person must see all of
    /// a link.
    fn leave_drawn(&self, cells: &mut Vec<(u16, u16, u16)>) {
        let used = |row: u16| {
            let line = Line(i32::from(row) - self.scrolled_lines() as i32);
            used_columns(&self.term.grid()[line][..], self.term.colors()) as u16
        };
        // Once for each row: a program can put hundreds of parts into one.
        let mut known = None;
        cells.retain_mut(|(row, first, last)| {
            let used = match known {
                Some((at, used)) if at == *row => used,
                _ => used(*row),
            };
            known = Some((*row, used));
            *last = (*last).min(used.saturating_sub(1));
            *first < used
        });
    }
}

/// The row on the screen.
fn visible_row<T>(term: &Term<T>, size: GridSize, line: Line) -> Option<u16> {
    let row = line.0 + term.grid().display_offset() as i32;
    u16::try_from(row).ok().filter(|row| *row < size.rows)
}

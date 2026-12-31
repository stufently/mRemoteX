//! Where the pointer is.

use gpui_kit::{Pixels, Point};

use super::TerminalView;

/// A cell of the window and a half of it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) col: u16,
    pub(super) row: u16,
    pub(super) right_half: bool,
}

impl Place {
    pub(super) fn same_cell(self, other: Self) -> bool {
        (self.col, self.row) == (other.col, other.row)
    }
}

impl TerminalView {
    /// The nearest cell, also for a position outside the terminal.
    pub(super) fn place(&self, position: Point<Pixels>) -> Place {
        let position = position - self.origin;
        let cell = |distance: Pixels, size: Pixels, count: u16| {
            // A conversion from a float stops at the limits, and NaN is 0.
            let halves = (distance / size * 2.) as u32;
            let last = u32::from(count) * 2 - 1;
            let half = if distance < Pixels::ZERO {
                0
            } else {
                halves.min(last)
            };
            ((half / 2) as u16, half % 2 == 1)
        };
        let (col, right_half) = cell(position.x, self.cell.width, self.size.cols);
        let (row, _) = cell(position.y, self.cell.height, self.size.rows);
        Place {
            col,
            row,
            right_half,
        }
    }

    /// The middle of a cell in the window.
    #[cfg(test)]
    pub fn middle_of(&self, col: u16, row: u16) -> Point<Pixels> {
        let (col, row) = (f32::from(col) + 0.5, f32::from(row) + 0.5);
        self.origin + gpui_kit::point(self.cell.width * col, self.cell.height * row)
    }
}

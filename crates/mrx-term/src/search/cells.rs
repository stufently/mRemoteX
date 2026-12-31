//! The cells of the grid by number, from the oldest one.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};

#[derive(Clone, Copy)]
pub(super) struct Cells {
    top: i32,
    pub columns: i64,
    pub last: i64,
}

impl Cells {
    pub fn of<T>(term: &Term<T>) -> Self {
        let columns = term.columns() as i64;
        Self {
            top: term.topmost_line().0,
            columns,
            last: term.total_lines() as i64 * columns - 1,
        }
    }

    pub fn index(self, point: Point) -> i64 {
        i64::from(point.line.0 - self.top) * self.columns + point.column.0 as i64
    }

    pub fn point(self, index: i64) -> Point {
        let line = Line((index / self.columns) as i32 + self.top);
        Point::new(line, Column((index % self.columns) as usize))
    }

    /// The first cell of this many rows before the one of `index`.
    pub fn row_start(self, index: i64, before: i64) -> i64 {
        ((index / self.columns - before) * self.columns).max(0)
    }

    /// The last cell of this many rows after the one of `index`.
    pub fn row_end(self, index: i64, after: i64) -> i64 {
        ((index / self.columns + after + 1) * self.columns - 1).min(self.last)
    }

    pub fn first_visible<T>(self, term: &Term<T>) -> i64 {
        let above = term.history_size() - term.grid().display_offset();
        above as i64 * self.columns
    }

    pub fn last_visible<T>(self, term: &Term<T>) -> i64 {
        self.first_visible(term) + term.screen_lines() as i64 * self.columns - 1
    }
}

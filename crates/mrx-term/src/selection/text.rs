//! The text between two cells, as the screen shows it.

use std::ops::RangeInclusive;

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};

use crate::screen::{is_wide, shows_space};

/// Not `selection_to_string` of the library: it copies hidden text, fails on parts of
/// wide characters, and ends whole lines with a line end, which a shell would run at once.
pub(super) fn between<T>(term: &Term<T>, start: Point, end: Point) -> String {
    let last = term.last_column().0;
    let mut text = String::new();
    for line in (start.line.0..=end.line.0).map(Line) {
        let from = if line == start.line {
            start.column.0
        } else {
            0
        };
        let to = if line == end.line { end.column.0 } else { last };
        push_row(&mut text, term, line, from..=to);
        let wraps = term.grid()[line][Column(last)]
            .flags
            .contains(Flags::WRAPLINE);
        if to == last && !wraps {
            text.push('\n');
        }
    }
    if text.ends_with('\n') {
        text.pop();
    }
    text
}

fn push_row<T>(text: &mut String, term: &Term<T>, line: Line, cols: RangeInclusive<usize>) {
    let cells = &term.grid()[line][..];
    let (mut col, mut end) = cols.into_inner();
    // The second half of a wide character means all of it.
    if col > 0 && is_wide(cells, col - 1) {
        col -= 1;
    }
    let wraps = cells[cells.len() - 1].flags.contains(Flags::WRAPLINE);
    if !wraps {
        let used = cells
            .iter()
            .enumerate()
            .rposition(|(col, cell)| !is_empty(cells, col, cell));
        let Some(used) = used else {
            return;
        };
        end = end.min(used);
    }
    // An empty cell because the wide character after it did not fit. The library would
    // add a character from the line above.
    if end == cells.len() - 1 && cells[end].flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
        end -= 1;
    }
    while col <= end {
        if shows_space(cells, col) {
            text.push(' ');
            col += 1;
        } else if cells[col].flags.contains(Flags::WIDE_CHAR_SPACER) {
            // It belongs to the hidden character before it.
            col += 1;
        } else {
            let plain = (col..=end).take_while(|col| !shows_space(cells, *col));
            let to = plain.last().unwrap_or(col);
            // The library knows the tab stops.
            let (start, end) = (Point::new(line, Column(col)), Point::new(line, Column(to)));
            text.push_str(&term.bounds_to_string(start, end));
            col = to + 1;
        }
    }
}

/// Spaces at the end of a line are not copied.
fn is_empty(cells: &[Cell], col: usize, cell: &Cell) -> bool {
    shows_space(cells, col) || cell.c == ' ' && cell.zerowidth().is_none()
}

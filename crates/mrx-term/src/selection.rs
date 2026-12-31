//! Text selected with the mouse. The library moves the selection together with the text
//! and drops it when the text goes.

mod text;
mod words;

use std::cmp::{max, min};
use std::ops::Range;

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Boundary, Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionRange, SelectionType};

use crate::model::TerminalModel;
use words::word_at;
pub(crate) use words::{after, before};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectionKind {
    Cells,
    Words,
    /// Whole lines, with the parts that did not fit into one row.
    Lines,
}

/// The word that a selection of words began with: one end of what is selected.
#[derive(Clone, Copy)]
pub(crate) struct FirstWord {
    cells: usize,
    /// It is the last word of the selection and not the first one.
    at_end: bool,
}

/// The cell is counted from the corner of the visible part. Cells outside it mean the
/// nearest ones.
impl TerminalModel {
    /// Begins a new selection. One of cells is empty until it is extended.
    pub fn select(&mut self, col: u16, row: u16, right_half: bool, kind: SelectionKind) {
        let (point, side) = (self.point(col, row), side(right_half));
        self.clear_selection();
        self.term.selection = Some(match kind {
            SelectionKind::Cells => Selection::new(SelectionType::Simple, point, side),
            SelectionKind::Lines => Selection::new(SelectionType::Lines, point, side),
            // The library has a selection of words too. It looks for them again in
            // every snapshot, and for the pair of a bracket in the whole scrollback.
            SelectionKind::Words => {
                let word = word_at(&self.term, point);
                self.first_word = Some(FirstWord {
                    cells: distance(word, self.term.columns()) + 1,
                    at_end: false,
                });
                whole_cells(word)
            }
        });
    }

    /// Moves the end of the selection. Does nothing if its text has gone.
    pub fn extend_selection(&mut self, col: u16, row: u16, right_half: bool) {
        let point = self.point(col, row);
        let term = &mut self.term;
        let top = term.topmost_line();
        let Some(selection) = &mut term.selection else {
            return;
        };
        if !selection.intersects_range(top..) {
            term.selection = None;
            return;
        }
        let Some(first) = &mut self.first_word else {
            selection.update(point, side(right_half));
            return;
        };
        let selection = selection.clone();
        let Some(range) = selection.to_range(term) else {
            return;
        };
        let (start, end) = if first.at_end {
            let start = range.end.sub(term, Boundary::Grid, first.cells - 1);
            (start, range.end)
        } else {
            let end = range.start.add(term, Boundary::Grid, first.cells - 1);
            (range.start, end)
        };
        let word = word_at(term, point);
        first.at_end = word.0 < start;
        term.selection = Some(whole_cells((min(word.0, start), max(word.1, end))));
    }

    pub fn clear_selection(&mut self) {
        self.first_word = None;
        self.searching.found = None;
        self.term.selection = None;
    }

    /// The selected text as the screen shows it, with `\n` between its lines. `None` if there is none.
    pub fn selected_text(&self) -> Option<String> {
        let term = &self.term;
        let range = selected_range(term).filter(|_| self.has_selection())?;
        let SelectionRange { start, end, .. } = range;
        Some(text::between(term, start, end)).filter(|text| !text.is_empty())
    }

    /// How many lines the view is above the last ones.
    pub fn scrolled_lines(&self) -> usize {
        self.term.grid().display_offset()
    }

    fn point(&self, col: u16, row: u16) -> Point {
        let size = self.size();
        let row = i32::from(row.min(size.rows - 1));
        Point::new(
            Line(row - self.scrolled_lines() as i32),
            Column(col.min(size.cols - 1).into()),
        )
    }
}

fn side(right_half: bool) -> Side {
    if right_half { Side::Right } else { Side::Left }
}

pub(crate) fn whole_cells((start, end): (Point, Point)) -> Selection {
    let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
    selection.update(end, Side::Right);
    selection
}

/// How many cells the second point is after the first one.
fn distance((start, end): (Point, Point), columns: usize) -> usize {
    let lines = (end.line.0 - start.line.0) as usize;
    lines * columns + end.column.0 - start.column.0
}

/// `None` if nothing is selected or the text is no longer there.
pub(crate) fn selected_range<T>(term: &Term<T>) -> Option<SelectionRange> {
    term.selection.as_ref()?.to_range(term)
}

/// The selected columns of a line.
pub(crate) fn selected_columns(
    range: Option<&SelectionRange>,
    line: Line,
    columns: usize,
) -> Range<usize> {
    let Some(range) = range.filter(|range| (range.start.line..=range.end.line).contains(&line))
    else {
        return 0..0;
    };
    let start = if line == range.start.line {
        range.start.column.0
    } else {
        0
    };
    let end = if line == range.end.line {
        range.end.column.0 + 1
    } else {
        columns
    };
    start..end
}

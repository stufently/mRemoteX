//! The match that is selected.

use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::Point;
use alacritty_terminal::selection::Selection;

use super::cells::Cells;
use super::find::find;
use super::{Query, SearchDirection};
use crate::model::TerminalModel;
use crate::selection::{selected_range, whole_cells};

/// The rows at the top that the field of the search can cover.
const COVERED_ROWS: i32 = 3;

/// The selection is a match, and nobody else has selected it.
pub(crate) struct Found {
    query: Query,
    direction: SearchDirection,
    /// What was selected before, while the lines are those of this state.
    before: Option<(Selection, u64)>,
    /// The search is over. The match stays, as if a person had selected it.
    is_kept: bool,
}

impl Found {
    /// The program can write something else over it. The library only drops a selection whose
    /// lines go.
    pub(crate) fn is_there<T>(&mut self, term: &Term<T>) -> bool {
        let Some(range) = selected_range(term) else {
            return false;
        };
        let cells = Cells::of(term);
        let (start, end) = (cells.index(range.start), cells.index(range.end));
        let way = match self.direction {
            SearchDirection::Older => (end, start),
            SearchDirection::Newer => (start, end),
        };
        let found = find(term, &mut self.query, self.direction, cells, way);
        found == Some((range.start, range.end))
    }
}

impl TerminalModel {
    pub(super) fn select_match(
        &mut self,
        (start, end): (Point, Point),
        query: &Query,
        direction: SearchDirection,
    ) {
        let is_there = self.has_selection();
        let last = self.searching.found.take();
        // After a step from match to match nobody wants to go back.
        let is_first = last.is_none_or(|last| last.into_inner().is_kept);
        let before = self.term.selection.take();
        let before = before.filter(|_| is_first && is_there);
        self.first_word = None;
        self.term.selection = Some(whole_cells((start, end)));
        self.searching.found = Some(
            Found {
                query: query.clone(),
                direction,
                before: before.map(|before| (before, self.searching.changes)),
                is_kept: false,
            }
            .into(),
        );
        self.show((start, end));
    }

    /// Scrolls only if it must, and then to the middle.
    fn show(&mut self, (start, end): (Point, Point)) {
        let (rows, offset) = (
            self.term.screen_lines() as i32,
            self.term.grid().display_offset() as i32,
        );
        let (first, last) = (start.line.0 + offset, end.line.0 + offset);
        if first < COVERED_ROWS || last >= rows {
            let free = (rows - 1 - (last - first)).max(0);
            self.term.scroll_display(Scroll::Delta(free / 2 - first));
        }
    }

    /// Another text is wanted: its search begins where the last one did. What a person has
    /// selected is selected again.
    pub fn forget_match(&mut self) {
        let found = self
            .searching
            .found
            .take_if(|found| !found.get_mut().is_kept);
        if let Some(found) = found {
            let changes = self.searching.changes;
            let before = found.into_inner().before;
            let before = before.filter(|(_, then)| *then == changes);
            self.term.selection = before.map(|(selection, _)| selection);
        }
    }

    /// The search is over, and the match stays selected.
    pub fn keep_match(&mut self) {
        if let Some(found) = &mut self.searching.found {
            found.get_mut().is_kept = true;
        }
    }

    /// Whether the selected text is still what somebody has selected.
    pub(crate) fn has_selection(&self) -> bool {
        let found = self.searching.found.as_ref();
        found.is_none_or(|found| found.borrow_mut().is_there(&self.term))
    }

    /// The first and the last row of the view with a part of the selection.
    pub fn selected_rows(&self) -> Option<(u16, u16)> {
        let range = selected_range(&self.term).filter(|_| self.has_selection())?;
        let offset = self.term.grid().display_offset() as i32;
        let rows = 0..self.term.screen_lines() as i32;
        let (first, last) = (range.start.line.0 + offset, range.end.line.0 + offset);
        let is_visible = last >= rows.start && first < rows.end;
        is_visible.then(|| (first.max(0) as u16, last.min(rows.end - 1) as u16))
    }
}

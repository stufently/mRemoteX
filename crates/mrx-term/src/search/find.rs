//! The way of a search through the cells.

use alacritty_terminal::Term;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::cell::Flags;

use super::cells::Cells;
use super::{MAX_CHARS, Query, SearchDirection};
use crate::screen::{is_wide, shows_space};

/// Rows for one part of a search: two or three milliseconds.
const PART_ROWS: i64 = 1000;

/// From one end to the other, and then the part before the start.
pub(super) struct Way {
    /// The state of the model that the cells are from.
    pub changes: u64,
    pub wrapped: bool,
    cells: Cells,
    direction: SearchDirection,
    /// Where matches may begin, seen in the direction of the search.
    next: i64,
    last: i64,
    /// The same for the part before the start.
    rest: Option<(i64, i64)>,
}

impl Way {
    /// `edge` is the last cell on the older side of the start.
    pub fn new(direction: SearchDirection, cells: Cells, edge: i64, changes: u64) -> Self {
        let ((next, last), rest) = match direction {
            SearchDirection::Older => ((edge, 0), (cells.last, edge + 1)),
            SearchDirection::Newer => ((edge + 1, cells.last), (0, edge)),
        };
        Self {
            changes,
            wrapped: false,
            cells,
            direction,
            next,
            last,
            rest: Some(rest),
        }
    }

    pub fn is_over(&self) -> bool {
        self.rest.is_none() && is_past(self.direction, self.next, self.last)
    }

    /// The first match in the next rows.
    pub fn look<T>(&mut self, term: &Term<T>, query: &mut Query) -> Option<(Point, Point)> {
        let (direction, cells) = (self.direction, self.cells);
        if is_past(direction, self.next, self.last) {
            (self.next, self.last) = self.rest.take()?;
            self.wrapped = true;
            if is_past(direction, self.next, self.last) {
                return None;
            }
        }
        // A match can begin in these rows and end after them.
        let more = reach(cells);
        let (part_end, end) = match direction {
            SearchDirection::Older => {
                let part_end = cells.row_start(self.next, PART_ROWS - 1).max(self.last);
                (part_end, cells.row_start(part_end, more))
            }
            SearchDirection::Newer => {
                let part_end = cells.row_end(self.next, PART_ROWS - 1).min(self.last);
                (part_end, cells.row_end(part_end, more))
            }
        };
        let found = find(term, query, direction, cells, (self.next, end));
        let begin = found.map(|(start, end)| match direction {
            SearchDirection::Older => cells.index(end),
            SearchDirection::Newer => cells.index(start),
        });
        self.next = after(direction, part_end);
        found.filter(|_| begin.is_some_and(|begin| !is_past(direction, begin, self.last)))
    }
}

/// How many more rows the longest query can take. Of each row a wide character can leave one
/// cell free.
pub(super) fn reach(cells: Cells) -> i64 {
    2 * MAX_CHARS as i64 / (cells.columns - 1) + 1
}

/// The first match between these cells that the screen shows.
pub(super) fn find<T>(
    term: &Term<T>,
    query: &mut Query,
    direction: SearchDirection,
    cells: Cells,
    (mut next, mut end): (i64, i64),
) -> Option<(Point, Point)> {
    let flags = |index| {
        let point = cells.point(index);
        term.grid()[point].flags
    };
    // Going left, the library steps from the first character of a row over the empty cell before
    // it, and would not see that the end was there.
    if direction == SearchDirection::Older
        && end > 0
        && flags(end - 1).contains(Flags::LEADING_WIDE_CHAR_SPACER)
    {
        end -= 1;
    }
    loop {
        while !is_past(direction, next, end) && !can_begin(term, direction, cells.point(next)) {
            next = after(direction, next);
        }
        if is_past(direction, next, end) {
            return None;
        }
        let (from, to) = (cells.point(next), cells.point(end));
        let found = match direction {
            SearchDirection::Older => term.regex_search_left(&mut query.0, from, to),
            SearchDirection::Newer => term.regex_search_right(&mut query.0, from, to),
        };
        let (start, stop) = found?.into_inner();
        // The text of the grid can be hidden, or a half of a wide character.
        let mut hidden = (cells.index(start)..=cells.index(stop)).filter(|index| {
            let point = cells.point(*index);
            shows_space(&term.grid()[point.line][..], point.column.0)
        });
        let hidden = match direction {
            SearchDirection::Older => hidden.next(),
            SearchDirection::Newer => hidden.next_back(),
        };
        match hidden {
            // No other match has this cell either.
            Some(hidden) => next = after(direction, hidden),
            None => return Some((start, stop)),
        }
    }
}

/// Whether a character begins here, seen in this direction. The library takes the empty cells
/// of a wide character for spaces if it begins there.
fn can_begin<T>(term: &Term<T>, direction: SearchDirection, point: Point) -> bool {
    let (cells, col) = (&term.grid()[point.line][..], point.column.0);
    let flags = cells[col].flags;
    if flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
        return false;
    }
    let is_second_half = flags.contains(Flags::WIDE_CHAR_SPACER);
    match direction {
        SearchDirection::Older if is_second_half => col > 0 && is_wide(cells, col - 1),
        SearchDirection::Older => !is_wide(cells, col),
        SearchDirection::Newer => !is_second_half,
    }
}

fn after(direction: SearchDirection, index: i64) -> i64 {
    match direction {
        SearchDirection::Older => index - 1,
        SearchDirection::Newer => index + 1,
    }
}

fn is_past(direction: SearchDirection, index: i64, last: i64) -> bool {
    match direction {
        SearchDirection::Older => index < last,
        SearchDirection::Newer => index > last,
    }
}

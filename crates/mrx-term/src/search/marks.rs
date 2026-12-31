//! The matches on the screen, for drawing.

use alacritty_terminal::Term;
use alacritty_terminal::term::cell::Flags;

use super::cells::Cells;
use super::find::{find, reach};
use super::{Query, SearchDirection};

/// For each visible cell whether it belongs to a match.
pub(crate) fn marks<T>(term: &Term<T>, query: &mut Query) -> Vec<bool> {
    let cells = Cells::of(term);
    let (first, last) = (cells.first_visible(term), cells.last_visible(term));
    let mut marks = vec![false; (last - first + 1) as usize];
    let wraps = |last_of_row: i64| {
        let point = cells.point(last_of_row);
        term.grid()[point].flags.contains(Flags::WRAPLINE)
    };
    // A match can have a part above or below the screen. One line can fill the whole scrollback,
    // so only as far as a match goes.
    let (mut next, mut end) = (first, last);
    for _ in 0..reach(cells) {
        if next > 0 && wraps(next - 1) {
            next -= cells.columns;
        }
        if end < cells.last && wraps(end) {
            end += cells.columns;
        }
    }
    while let Some((start, stop)) = find(term, query, SearchDirection::Newer, cells, (next, end)) {
        next = cells.index(stop) + 1;
        for index in cells.index(start).max(first)..=cells.index(stop).min(last) {
            marks[(index - first) as usize] = true;
        }
    }
    marks
}

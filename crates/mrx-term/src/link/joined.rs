//! Addresses that a program has broken over several rows by itself. Agents do so with each text, and
//! the terminal knows nothing of it.
//!
//! Nothing proves that two rows are one address: the lower one can be a line of its own, such as a
//! password, so the person is always asked. They may be one if the upper one is full, or ends where a long word may be broken and
//! the next part of it had no place, and if the lower one begins where the text of the upper one does.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags};

use super::written::ends_text;
use super::{EMPTY, bare};
use crate::screen::shows_space;

/// They stand before each row of a quotation.
const QUOTES: [char; 5] = ['>', '▎', '▌', '▏', '┃'];
/// A program breaks a long word after these.
const BREAKS: [char; 3] = ['/', '?', '-'];
/// The longest word, such as the first one of the next sentence, that may follow by chance.
const WORD: usize = 14;

/// Between two rows.
pub(super) struct Seam {
    pub(super) end: Point,
    pub(super) begin: Point,
}

/// The text of this cell goes on in the next row.
pub(super) fn below<T>(term: &Term<T>, point: Point) -> Option<Seam> {
    seam(term, point.line, point.column.0).filter(|seam| seam.end == point)
}

/// The text of this cell comes from the row before.
pub(super) fn above<T>(term: &Term<T>, point: Point) -> Option<Seam> {
    seam(term, point.line - 1i32, point.column.0).filter(|seam| seam.begin == point)
}

fn seam<T>(term: &Term<T>, line: Line, column: usize) -> Option<Seam> {
    if line < term.topmost_line() || line >= term.bottommost_line() {
        return None;
    }
    let (upper, lower) = (&term.grid()[line][..], &term.grid()[line + 1i32][..]);
    let (mut left, mut right) = pane(upper, column)?;
    if pane(lower, left) != Some((left, right)) {
        return None;
    }
    let is_padded = |cells| is_space(cells, left) && is_space(cells, right);
    let is_framed = left > 0 && right + 1 < upper.len() && left + 2 <= right;
    if is_framed && is_padded(upper) && is_padded(lower) {
        (left, right) = (left + 1, right - 1);
    }

    let end = (left..=right).rev().find(|at| !is_space(upper, *at))?;
    if upper[right].flags.contains(Flags::WRAPLINE) {
        return None;
    }
    let begin = begin(upper, lower, left, right)?;
    let (end_at, begin_at) = (
        Point::new(line, Column(end)),
        Point::new(line + 1i32, Column(begin)),
    );
    let is_text = !ends_text(term, end_at) && !ends_text(term, begin_at);
    let word = word(lower, begin, right);
    if !is_text || !looks_same(&upper[end], &lower[begin]) || begins_another(&word) {
        return None;
    }
    let after = begin + word.len();
    if is_mark(&word) && (after..=right).any(|at| !is_space(lower, at)) {
        return None;
    }
    let had_no_place = BREAKS.contains(&upper[end].c) && first_part(&word) > right - end;
    // Codex leaves one cell free beside a table.
    let is_full = end == right || end + 1 == right && !is_plain(&word);
    if !(is_full || had_no_place) || !starts(upper, left, end).contains(&begin) {
        return None;
    }
    Some(Seam {
        end: end_at,
        begin: begin_at,
    })
}

/// The columns between the borders around this one.
pub(super) fn pane(cells: &[Cell], column: usize) -> Option<(usize, usize)> {
    let is_border = |cell: &Cell| matches!(cell.c, '│' | '┃' | '║' | '┆' | '┇' | '┊' | '┋' | '├'..='┫' | '┼'..='╋' | '╞'..='╣');
    if is_border(&cells[column]) {
        return None;
    }
    let left = cells[..column].iter().rposition(is_border);
    let right = cells[column..].iter().position(is_border);
    Some((
        left.map_or(0, |at| at + 1),
        right.map_or(cells.len(), |at| column + at) - 1,
    ))
}

/// The first column of the text in the lower row, after the marks of a quotation that both have.
pub(super) fn begin(upper: &[Cell], lower: &[Cell], left: usize, right: usize) -> Option<usize> {
    (left..=right).find(|at| {
        let c = lower[*at].c;
        !is_space(lower, *at) && !(QUOTES.contains(&c) && upper[*at].c == c)
    })
}

/// Where a text begins in this row: at its first character, after each mark of a list or of an agent,
/// and where the last word does.
fn starts(cells: &[Cell], left: usize, end: usize) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut at = left;
    while let Some(start) = (at..=end).find(|at| !is_space(cells, *at)) {
        starts.push(start);
        let word = word(cells, start, end);
        if !is_mark(&word) {
            break;
        }
        at = start + word.len();
    }
    let last = (left..=end).rev().take_while(|at| !is_space(cells, *at));
    starts.extend(last.last());
    starts
}

/// One character for each cell, up to a space.
fn word(cells: &[Cell], start: usize, last: usize) -> Vec<char> {
    let columns = (start..=last).take_while(|at| !is_space(cells, *at));
    columns.map(|at| cells[at].c).collect()
}

pub(super) fn is_space(cells: &[Cell], column: usize) -> bool {
    let cell = &cells[column];
    shows_space(cells, column) || !cell.flags.intersects(EMPTY) && cell.c.is_whitespace()
}

fn looks_same(one: &Cell, other: &Cell) -> bool {
    let look = |cell: &Cell| (cell.fg, cell.bg, cell.flags.contains(Flags::INVERSE));
    look(one) == look(other)
}

/// Before a point of a list or the words of an agent: `-`, `●`, `12.`.
fn is_mark(word: &[char]) -> bool {
    match word {
        [digits @ .., '.' | ')'] if !digits.is_empty() => {
            digits.len() < 4 && digits.iter().all(char::is_ascii_digit)
        }
        _ => word
            .iter()
            .all(|c| "-*+>#".contains(*c) || !c.is_ascii() && !c.is_alphanumeric()),
    }
}

/// A short word or number, as in any sentence.
fn is_plain(word: &[char]) -> bool {
    let all = |is: fn(char) -> bool| word.iter().all(|c| is(*c) || "-'.,;:!?()\"".contains(*c));
    word.len() <= WORD && (all(char::is_alphabetic) || all(|c| c.is_ascii_digit()))
}

/// How many cells come before the next place for a break.
fn first_part(word: &[char]) -> usize {
    let breaks = |pair: &[char]| BREAKS.contains(&pair[0]) && !pair[1].is_ascii_digit();
    let end = word.windows(2).position(breaks);
    end.map_or(word.len(), |at| at + 1)
}

/// An address of its own, also without a scheme.
fn begins_another(word: &[char]) -> bool {
    let start = word.iter().position(|c| c.is_alphanumeric());
    let word = &word[start.unwrap_or(word.len())..];
    let text: String = word.iter().collect();
    let scheme = text.split_once("://").map(|(scheme, _)| scheme);
    let www = text.get(..4);
    www.is_some_and(|www| www.eq_ignore_ascii_case("www."))
        || bare::start(word) == Some(0)
        || scheme.is_some_and(|scheme| {
            scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
}

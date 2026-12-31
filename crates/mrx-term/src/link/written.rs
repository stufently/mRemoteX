//! Links in ordinary text.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Point;

use super::address::WebAddress;
use super::{Doubt, EMPTY, Link, visible_row};
use crate::model::GridSize;
use crate::screen::{is_wide, shows_space};
use crate::selection::{after, before};

/// How far a text is followed each way, in cells. A longer address is refused anyway, and output
/// without spaces can fill the whole scrollback.
const MAX_CELLS: usize = 2 * 2048;

pub(super) fn link<T>(term: &Term<T>, size: GridSize, point: Point) -> Option<Link> {
    if ends_text(term, point) {
        return None;
    }
    let mut points = follow(term, point, before)?;
    points.reverse();
    points.push(point);
    points.extend(follow(term, point, after)?);
    let mut goes_on = goes_on(term, *points.last()?);
    let letters = points.into_iter().flat_map(|at| letters_at(term, at));
    let mut letters: Vec<_> = letters.collect();

    let start = start(&letters)?;
    if let Some('\'') = start.checked_sub(1).map(|at| letters[at].0) {
        let end = letters[start..].iter().position(|(c, _)| *c == '\'');
        if let Some(end) = end {
            letters.truncate(start + end);
            goes_on = false;
        }
    }
    let letters = &letters[start..];
    let kept = kept(letters);
    let (first, last) = (letters.first()?.1, letters[..kept].last()?.1);
    if !(first..=last).contains(&point) {
        return None;
    }
    let text: String = letters[..kept].iter().map(|(c, _)| c).collect();
    let is_cut = goes_on
        || is_cut(term, letters.last()?.1)
        || letters[kept..].iter().filter(|(c, _)| *c == '.').count() > 2;
    Some(Link {
        address: WebAddress::parse(&text)?,
        doubt: is_cut.then_some(Doubt::MayBeCut),
        cells: cells(term, size, first, last),
    })
}

/// Where the first address begins. Another one in it is a part of it.
fn start(letters: &[(char, Point)]) -> Option<usize> {
    let begins = |at: usize, scheme: &str| {
        let mut rest = letters[at..].iter().map(|(c, _)| c.to_ascii_lowercase());
        scheme.chars().all(|c| rest.next() == Some(c))
    };
    (0..letters.len()).find(|&at| {
        let in_word = at > 0 && {
            let c = letters[at - 1].0;
            c.is_alphanumeric() || "+-.".contains(c)
        };
        !in_word && (begins(at, "http://") || begins(at, "https://"))
    })
}

/// How many letters are left without the punctuation of the sentence around the link.
fn kept(letters: &[(char, Point)]) -> usize {
    // Counted once: the server chooses how many there are.
    let count = |c: char| letters.iter().filter(|(is, _)| *is == c).count();
    let without_start = |open, close| count(close).saturating_sub(count(open));
    let (mut round, mut square, mut curly) = (
        without_start('(', ')'),
        without_start('[', ']'),
        without_start('{', '}'),
    );
    let extra = letters.iter().rev().take_while(|(c, _)| {
        let left = match c {
            ')' => &mut round,
            ']' => &mut square,
            '}' => &mut curly,
            c => return ".,;:!?'*".contains(*c),
        };
        let is_extra = *left > 0;
        *left = left.saturating_sub(1);
        is_extra
    });
    letters.len() - extra.count()
}

/// Whether the program may have had no more space: at the right edge, at the border of a pane,
/// or if it says so itself.
fn is_cut<T>(term: &Term<T>, end: Point) -> bool {
    let cells = &term.grid()[end.line][..];
    let next = end.column.0 + if is_wide(cells, end.column.0) { 2 } else { 1 };
    (cells.get(next)).is_none_or(|cell| matches!(cell.c, '\u{2500}'..='\u{257f}' | '…'))
}

/// Whether a sign comes after this cell that a person may take for a part of the address, such as a
/// picture. What ends a sentence, a quotation or a bracket is none. The full stop of full width is
/// one: a browser reads it as a dot.
fn goes_on<T>(term: &Term<T>, end: Point) -> bool {
    let Some(next) = after(term, end) else {
        return false;
    };
    let c = term.grid()[next].c;
    !shows_space(&term.grid()[next.line][..], next.column.0)
        && !c.is_ascii()
        && !c.is_alphanumeric()
        && !c.is_whitespace()
        && !"«»‹›“”„‟‘’‚‛。、，；：！？｡､،؛؟۔।॥։።（）［］｛｝「」『』【】〈〉《》〔〕〖〗〘〙〚〛｢｣"
            .contains(c)
}

/// The cells after this one. `None`: there is no end near enough.
fn follow<T>(
    term: &Term<T>,
    mut point: Point,
    step: impl Fn(&Term<T>, Point) -> Option<Point>,
) -> Option<Vec<Point>> {
    let mut points = Vec::new();
    for _ in 0..MAX_CELLS {
        match step(term, point).filter(|next| !ends_text(term, *next)) {
            Some(next) => point = next,
            None => return Some(points),
        }
        points.push(point);
    }
    None
}

/// A character and its cell, and after it the marks on it.
fn letters_at<T>(term: &Term<T>, point: Point) -> impl Iterator<Item = (char, Point)> {
    let cell = &term.grid()[point];
    let is_empty = cell.flags.intersects(EMPTY);
    let marks = cell.zerowidth().unwrap_or_default().iter().copied();
    let all = std::iter::once(cell.c).chain(marks);
    all.filter(move |_| !is_empty).map(move |c| (c, point))
}

/// Letters of all scripts can be in an address, but not their signs.
fn ends_text<T>(term: &Term<T>, point: Point) -> bool {
    if shows_space(&term.grid()[point.line][..], point.column.0) {
        return true;
    }
    let cell = &term.grid()[point];
    let c = cell.c;
    !cell.flags.intersects(EMPTY)
        && (cell.hyperlink().is_some()
            || if c.is_ascii() {
                c.is_ascii_whitespace() || c.is_ascii_control() || "\"<>`\\|^".contains(c)
            } else {
                !c.is_alphanumeric()
            })
}

fn cells<T>(term: &Term<T>, size: GridSize, first: Point, last: Point) -> Vec<(u16, u16, u16)> {
    let lines = (first.line.0..=last.line.0).map(alacritty_terminal::index::Line);
    let rows = lines.filter_map(|line| {
        let row = visible_row(term, size, line)?;
        let start = if line == first.line {
            first.column.0
        } else {
            0
        };
        let end = if line == last.line {
            let is_wide = is_wide(&term.grid()[line][..], last.column.0);
            last.column.0 + usize::from(is_wide)
        } else {
            term.last_column().0
        };
        Some((row, start as u16, end as u16))
    });
    rows.collect()
}

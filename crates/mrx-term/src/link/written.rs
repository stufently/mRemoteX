//! Links in ordinary text.

use alacritty_terminal::Term;
use alacritty_terminal::index::Point;

use super::address::WebAddress;
use super::follow::text_around;
use super::joined::Seam;
use super::{Doubt, EMPTY, Link, bare, visible_row};
use crate::model::GridSize;
use crate::screen::{is_wide, shows_space};
use crate::selection::after;

pub(super) fn link<T>(term: &Term<T>, size: GridSize, point: Point) -> Option<Link> {
    if ends_text(term, point) {
        return None;
    }
    let (points, seams) = text_around(term, point)?;
    let mut goes_on = goes_on(term, *points.last()?);
    let letters = points.iter().flat_map(|at| letters_at(term, *at));
    let mut letters: Vec<_> = letters.collect();

    let written = start(&letters);
    let start = written.or_else(|| {
        let text: Vec<_> = letters.iter().map(|(c, _)| *c).collect();
        bare::start(&text)
    })?;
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
    let mut text: String = letters[..kept].iter().map(|(c, _)| c).collect();
    if written.is_none() {
        text.insert_str(0, "https://");
    }
    let points: Vec<_> = points
        .into_iter()
        .filter(|at| (first..=last).contains(at))
        .collect();
    let is_cut = goes_on
        || is_cut(term, letters.last()?.1)
        || letters[kept..].iter().filter(|(c, _)| *c == '.').count() > 2;
    Some(Link {
        address: WebAddress::parse(&text)?,
        doubt: if written.is_none() {
            Some(Doubt::NoScheme)
        } else if !belong_together(&letters[..kept], &points, &seams) {
            Some(Doubt::Joined)
        } else {
            is_cut.then_some(Doubt::MayBeCut)
        },
        cells: cells(term, size, &points),
    })
}

/// Whether each row surely goes on with the one before. No program breaks an address that has place
/// in one row, and the host must be in the first one: a wrong one would be the address of somebody else.
fn belong_together(letters: &[(char, Point)], points: &[Point], seams: &[Seam]) -> bool {
    let (first, last) = (points[0], points[points.len() - 1]);
    let mut seams = seams
        .iter()
        .filter(|seam| first < seam.begin && seam.begin <= last);
    // After the two slashes of the scheme.
    let path = letters.iter().skip(8).find(|(c, _)| "/?#".contains(*c));
    seams.all(|seam| {
        let has_host = path.is_some_and(|(_, at)| *at < seam.begin);
        seam.is_clear && has_host && points.len() > seam.width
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

/// A character and its cell, and after it the marks on it.
fn letters_at<T>(term: &Term<T>, point: Point) -> impl Iterator<Item = (char, Point)> {
    let cell = &term.grid()[point];
    let is_empty = cell.flags.intersects(EMPTY);
    let marks = cell.zerowidth().unwrap_or_default().iter().copied();
    let all = std::iter::once(cell.c).chain(marks);
    all.filter(move |_| !is_empty).map(move |c| (c, point))
}

/// Letters of all scripts can be in an address, but not their signs.
pub(super) fn ends_text<T>(term: &Term<T>, point: Point) -> bool {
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

/// The parts of the rows on the screen.
fn cells<T>(term: &Term<T>, size: GridSize, points: &[Point]) -> Vec<(u16, u16, u16)> {
    let parts = points.chunk_by(|one, next| one.line == next.line);
    let parts = parts.filter_map(|part| {
        let (first, last) = (part[0], part[part.len() - 1]);
        let row = visible_row(term, size, first.line)?;
        // Both halves of the last character.
        let is_wide = is_wide(&term.grid()[last.line][..], last.column.0);
        let end = last.column.0 + usize::from(is_wide);
        Some((row, first.column.0 as u16, end as u16))
    });
    parts.collect()
}

//! Splits runs into parts that can be drawn at once.

use mrx_term::Run;
use unicode_width::UnicodeWidthChar;

use crate::terminal_view::blocks;

/// A part of a run that is drawn at its own column.
#[derive(PartialEq, Eq, Debug)]
pub(super) struct Piece<'a> {
    pub(super) col: u16,
    pub(super) cols: u16,
    pub(super) text: &'a str,
    pub(super) kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// Every character has one cell and a glyph in the terminal font.
    Simple,
    /// The same for box drawing.
    Lines,
    /// The same block element in every cell.
    Block(char),
    /// One character, perhaps from another font.
    Other,
}

impl Kind {
    fn of(text: &str) -> Self {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if blocks::is_block(c) => Self::Block(c),
            _ if text.chars().all(is_simple) => Self::Simple,
            _ if text.chars().all(is_line) => Self::Lines,
            _ => Self::Other,
        }
    }
}

/// Splits a run so that no glyph can move the ones after it: characters that may
/// come from another font, with another width, are drawn one by one.
pub(super) fn pieces(run: &Run) -> Vec<Piece<'_>> {
    let mut pieces: Vec<Piece<'_>> = Vec::new();
    let mut start = 0;
    for (col, text) in (run.col..).zip(split(&run.text)) {
        let kind = Kind::of(text);
        match pieces.last_mut() {
            Some(last) if last.kind == kind && kind != Kind::Other => {
                last.cols += 1;
                last.text = &run.text[start..][..last.text.len() + text.len()];
            }
            _ => {
                start = text.as_ptr() as usize - run.text.as_ptr() as usize;
                pieces.push(Piece {
                    col,
                    cols: 1,
                    text,
                    kind,
                });
            }
        }
    }
    // A wide character has a run of its own.
    if let [only] = &mut pieces[..]
        && only.kind == Kind::Other
    {
        only.cols = run.width;
    }
    pieces
}

/// Splits text into characters together with their combining marks.
pub(super) fn split(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let next = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.width() != Some(0));
        let (first, tail) = rest.split_at(next.map_or(rest.len(), |(index, _)| index));
        rest = tail;
        (!first.is_empty()).then_some(first)
    })
}

/// Box drawing: both terminal fonts have it.
fn is_line(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{257f}')
}

/// Latin, Greek and Cyrillic: both terminal fonts have them.
fn is_simple(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{17f}'
        | '\u{391}'..='\u{3c9}' | '\u{401}'..='\u{45f}')
}

pub(super) fn piece_at(line: &[Run], col: u16) -> Option<(Piece<'_>, &Run)> {
    let run = line
        .iter()
        .find(|run| (run.col..run.col + run.width).contains(&col))?;
    let mut piece = pieces(run)
        .into_iter()
        .find(|piece| (piece.col..piece.col + piece.cols).contains(&col))?;
    if piece.kind != Kind::Other {
        let index = usize::from(col - piece.col);
        piece.text = split(piece.text).nth(index)?;
        piece.col = col;
        piece.cols = 1;
    }
    Some((piece, run))
}

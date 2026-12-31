//! Links that a program has made with OSC 8: a text and an address that is not in it.

use alacritty_terminal::Term;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::Hyperlink;

use super::address::WebAddress;
use super::claim::names_other_host;
use super::{Doubt, EMPTY, Link};
use crate::model::GridSize;
use crate::screen::{is_wide, shows_space};

/// All visible parts of the link: a program can write between them.
pub(super) fn link<T>(term: &Term<T>, size: GridSize, target: &Hyperlink) -> Option<Link> {
    let address = WebAddress::parse(target.uri())?;
    let mut cells: Vec<(u16, u16, u16)> = Vec::new();
    let mut text = String::new();
    for row in 0..size.rows {
        let line = Line(i32::from(row) - term.grid().display_offset() as i32);
        let line = &term.grid()[line][..];
        for column in 0..size.cols {
            let cell = &line[usize::from(column)];
            if cell.hyperlink().as_ref() != Some(target) || shows_space(line, column.into()) {
                continue;
            }
            match cells.last_mut() {
                Some((at, _, last)) if *at == row && *last + 1 == column => *last = column,
                last => {
                    // A text that has filled its row goes on in the next one. A wide character may
                    // not have had enough space in the last cell.
                    let width = if is_wide(line, column.into()) { 2 } else { 1 };
                    let goes_on = last.is_some_and(|(at, _, last)| {
                        *at + 1 == row && *last + width >= size.cols && column == 0
                    });
                    if !goes_on {
                        text.push(' ');
                    }
                    cells.push((row, column, column));
                }
            }
            if !cell.flags.intersects(EMPTY) {
                // Without the marks: they can be invisible and part a name.
                text.push(cell.c);
            }
        }
    }
    let doubt = names_other_host(&text, &address).then_some(Doubt::OtherText);
    Some(Link {
        address,
        doubt,
        cells,
    })
}

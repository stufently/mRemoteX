//! Links that a program has made with OSC 8: a text and an address that is not in it.

use alacritty_terminal::Term;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::{Flags, Hyperlink};

use super::address::WebAddress;
use super::claim::names_other_host;
use super::joined::pane;
use super::{Doubt, EMPTY, Link};
use crate::model::GridSize;
use crate::screen::{is_wide, shows_space};

/// Where a text goes on in the next row, but the terminal has not wrapped it. No cell has it.
const BROKEN: char = '\n';

/// Its first and last column.
type Pane = Option<(usize, usize)>;

/// All visible parts of the link: a program can write between them. Each row of an address that was
/// broken is no name of its own.
pub(super) fn link<T>(term: &Term<T>, size: GridSize, target: &Hyperlink) -> Option<Link> {
    let address = WebAddress::parse(target.uri())?;
    let mut cells: Vec<(u16, u16, u16)> = Vec::new();
    // What is written, with its pane and the row where it ends.
    let mut texts: Vec<(Pane, u16, String)> = Vec::new();
    let line_of = |row: u16| {
        let line = Line(i32::from(row) - term.grid().display_offset() as i32);
        &term.grid()[line][..]
    };
    let is_wrapped = |row| {
        let last = line_of(row).last();
        last.is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
    };
    for row in 0..size.rows {
        let line = line_of(row);
        for column in 0..size.cols {
            let cell = &line[usize::from(column)];
            let is_part = (cell.hyperlink()).is_some_and(|link| is_same(&link, target));
            if !is_part || shows_space(line, column.into()) {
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
                        texts.push((pane(line, column.into()), row, String::new()));
                    } else if !is_wrapped(row - 1)
                        && let Some((.., text)) = texts.last_mut()
                    {
                        text.push(BROKEN);
                    }
                    cells.push((row, column, column));
                }
            }
            if let Some((_, end, text)) = texts.last_mut() {
                *end = row;
                if !cell.flags.intersects(EMPTY) {
                    // Without the marks: they can be invisible and part a name.
                    text.push(cell.c);
                }
            }
        }
    }
    let text = without_address(&texts, target.uri());
    let doubt = names_other_host(&text, &address).then_some(Doubt::OtherText);
    Some(Link {
        address,
        doubt,
        cells,
    })
}

/// A program that gives a link no name can set it again for each few letters. Then the terminal, or
/// tmux before it, makes up a name for each.
fn is_same(one: &Hyperlink, other: &Hyperlink) -> bool {
    let is_made_up =
        |link: &Hyperlink| link.id().ends_with("_alacritty") || link.id().starts_with("tmux");
    one == other || is_made_up(one) && is_made_up(other) && one.uri() == other.uri()
}

/// Leaves out what is the address itself, from its start and from row to row in the same pane. All of
/// its host must be in one piece: the start of a host is the name of another one.
fn without_address(texts: &[(Pane, u16, String)], address: &str) -> String {
    let host = address.find("://").map_or(0, |at| at + 3);
    let end = address[host..].find(['/', '?', '#']);
    let host_end = end.map_or(address.len(), |at| host + at);
    let mut rest = String::new();
    // How much of the address the last text has come to, its pane and its row.
    let mut done = (0, None, 0);
    for (pane, row, broken) in texts {
        let piece = broken.find(BROKEN).unwrap_or(broken.len());
        let text = broken.replace(BROKEN, "");
        let goes_on = done.0 > 0 && (done.1, done.2 + 1) == (*pane, *row);
        let end = if goes_on && address[done.0..].starts_with(&text) {
            done.0 + text.len()
        } else if piece >= host_end && address.starts_with(&text) {
            text.len()
        } else {
            // As one and in its pieces: a person may read either.
            rest.extend([" ", &text, " ", broken]);
            0
        };
        done = (end % address.len(), *pane, *row);
    }
    rest
}

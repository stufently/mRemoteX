//! Links that a program has made with OSC 8: a text and an address that is not in it.

use alacritty_terminal::Term;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::Hyperlink;

use super::address::WebAddress;
use super::claim::names_other_host;
use super::{Doubt, EMPTY, Link};
use crate::model::GridSize;
use crate::screen::{is_wide, shows_space};

/// All visible parts of the link: a program can write between them. Each row of an address that was
/// broken is no name of its own.
pub(super) fn link<T>(term: &Term<T>, size: GridSize, target: &Hyperlink) -> Option<Link> {
    let address = WebAddress::parse(target.uri())?;
    let mut cells: Vec<(u16, u16, u16)> = Vec::new();
    // What is written, with the row where it ends.
    let mut texts: Vec<(u16, String)> = Vec::new();
    for row in 0..size.rows {
        let line = Line(i32::from(row) - term.grid().display_offset() as i32);
        let line = &term.grid()[line][..];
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
                        texts.push((row, String::new()));
                    }
                    cells.push((row, column, column));
                }
            }
            if let Some((end, text)) = texts.last_mut() {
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

/// Leaves out what is the address itself, from its start and from row to row, if all of its host is
/// there: the start of a host is the name of another one.
fn without_address(texts: &[(u16, String)], address: &str) -> String {
    let host = address.find("://").map_or(0, |at| at + 3);
    let end = address[host..].find(['/', '?', '#']);
    let host_end = end.map_or(address.len(), |at| host + at);
    // The second one waits for the rest of the host.
    let (mut rest, mut waiting) = (String::new(), String::new());
    // How much of the address the last text has come to, and its row.
    let mut done = (0, 0);
    for (row, text) in texts {
        let goes_on = |from: usize| address[from..].starts_with(text.as_str());
        if done.0 > 0 && *row == done.1 + 1 && goes_on(done.0) {
            done.0 += text.len();
        } else {
            rest.push_str(&std::mem::take(&mut waiting));
            rest.push(' ');
            done.0 = if goes_on(0) { text.len() } else { 0 };
        }
        done.1 = *row;
        if done.0 == 0 {
            rest.push_str(text);
        } else if done.0 < host_end {
            waiting.push_str(text);
        } else {
            waiting.clear();
        }
        done.0 %= address.len();
    }
    rest + &waiting
}

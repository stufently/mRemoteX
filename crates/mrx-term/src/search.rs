//! Looking for a text in the scrollback and on the screen, with the search of the library.
//!
//! The model is locked while it is searched, so a search goes in parts. What is found becomes the
//! selection: the library moves that together with the text.

mod cells;
mod find;
mod found;
mod marks;

use std::cell::RefCell;

use alacritty_terminal::term::search::RegexSearch;

use crate::model::TerminalModel;
use crate::selection::selected_range;
use cells::Cells;
use find::Way;
use found::Found;
pub(crate) use marks::marks;

/// The automaton of a long query takes memory and time.
const MAX_CHARS: usize = 200;
/// So often the output can interrupt a search. After that it goes on to its end at once.
const MAX_STARTS: u8 = 3;

/// A text to look for. Without a capital letter, the case does not matter. Nothing prints it.
#[derive(Clone)]
pub struct Query(RegexSearch);

impl Query {
    /// None: the text is empty or too long.
    pub fn new(text: &str) -> Option<Self> {
        if text.is_empty() || text.chars().nth(MAX_CHARS).is_some() {
            return None;
        }
        RegexSearch::new(&escape(text)).ok().map(Self)
    }
}

/// The library only knows regular expressions.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\.+*?()|[]{}^$#&-~".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SearchDirection {
    /// Up, to the oldest line.
    Older,
    Newer,
}

/// How far a search is.
pub struct Progress {
    direction: SearchDirection,
    way: Option<Way>,
    starts: u8,
}

impl Progress {
    /// Begins next to the selection, or without one at the lower end of what is visible.
    pub fn new(direction: SearchDirection) -> Self {
        Self {
            direction,
            way: None,
            starts: 0,
        }
    }
}

pub enum Step {
    /// Call it again. Others can have the model meanwhile.
    More(Progress),
    /// It is selected and on the screen. `wrapped`: the search has gone on from the other end.
    Match {
        wrapped: bool,
    },
    Nothing,
    /// Nobody wants it any more. The selection and the view are as before.
    Unwanted,
}

/// What the model knows of searches.
#[derive(Default)]
pub(crate) struct Searching {
    /// Grows with each change of the lines: a place from before counts no more.
    changes: u64,
    /// The search of the library changes its automaton, and a snapshot does not change the model.
    pub(crate) highlight: RefCell<Option<Query>>,
    /// None: there is no selection, or it is no match.
    pub(crate) found: Option<RefCell<Found>>,
}

impl Searching {
    pub(crate) fn lines_change(&mut self) {
        self.changes += 1;
    }
}

impl TerminalModel {
    /// One part of a search, or the rest of it. `wanted` is asked after each part, and right before
    /// the selection and the view change.
    pub fn search_step(
        &mut self,
        query: &mut Query,
        mut progress: Progress,
        wanted: &dyn Fn() -> bool,
    ) -> Step {
        if !wanted() {
            return Step::Unwanted;
        }
        let changes = self.searching.changes;
        let way = progress.way.take().filter(|way| way.changes == changes);
        let mut way = way.unwrap_or_else(|| {
            progress.starts += 1;
            self.begin(progress.direction)
        });
        loop {
            if let Some((start, end)) = way.look(&self.term, query) {
                if !wanted() {
                    return Step::Unwanted;
                }
                self.select_match((start, end), query, progress.direction);
                return Step::Match {
                    wrapped: way.wrapped,
                };
            }
            if way.is_over() {
                return Step::Nothing;
            }
            if progress.starts <= MAX_STARTS {
                progress.way = Some(way);
                return Step::More(progress);
            }
            if !wanted() {
                return Step::Unwanted;
            }
        }
    }

    fn begin(&self, direction: SearchDirection) -> Way {
        let cells = Cells::of(&self.term);
        // The last cell on the older side of the place where it begins.
        let selected = selected_range(&self.term).filter(|_| self.has_selection());
        let edge = match (selected, direction) {
            (Some(range), SearchDirection::Older) => cells.index(range.start) - 1,
            (Some(range), SearchDirection::Newer) => cells.index(range.end),
            (None, _) => cells.last_visible(&self.term),
        };
        Way::new(direction, cells, edge, self.searching.changes)
    }

    /// Marks this text in each snapshot from now on.
    pub fn set_highlight(&mut self, query: Option<Query>) {
        self.searching.highlight = RefCell::new(query);
    }
}

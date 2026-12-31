//! Searching the text of the terminal, in the background. The match becomes the selection, but
//! nothing is copied.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::{Context, EventEmitter, Task};
use mrx_term::{Progress, Query, SearchDirection, Step};

use super::{SharedTerminal, TerminalView};

/// The search that somebody wants now.
#[derive(Default)]
pub(super) struct Searching {
    /// Its number. A search asks for it right before it changes anything.
    current: Arc<AtomicU64>,
    task: Option<Task<()>>,
    /// The selection is a match, or going to be one.
    selects: bool,
}

/// A search has come to its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Searched {
    Found,
    /// After the last line, or before the first one.
    FoundFromTheOtherEnd,
    Nothing,
}

impl EventEmitter<Searched> for TerminalView {}

impl TerminalView {
    /// The text in the field has changed. Looks for it from the lower end of what is visible, or
    /// from what somebody has selected, and marks it everywhere.
    pub fn search_for(&mut self, text: String, cx: &mut Context<Self>) {
        self.stop_search();
        let mut model = self.shared.model.lock();
        if self.searching.selects {
            // The new text can be at the same place.
            model.clear_selection();
        }
        model.set_highlight(None);
        drop(model);
        self.shared.dirty.store(true, Ordering::Release);
        if !text.is_empty() {
            self.search_on(text, SearchDirection::Older, cx);
        }
    }

    /// Goes on from the last match.
    pub fn search_on(&mut self, text: String, direction: SearchDirection, cx: &mut Context<Self>) {
        self.stop_search();
        self.searching.selects = true;
        // What is typed later drops the match and goes back to the last lines.
        self.mouse.selected = true;
        self.scrolled_back = true;
        let number = self.searching.current.load(Ordering::Relaxed);
        let (shared, current) = (self.shared.clone(), self.searching.current.clone());
        let search = cx.background_executor().spawn(async move {
            let is_wanted = || current.load(Ordering::Relaxed) == number;
            search(&shared, &text, direction, &is_wanted)
        });
        self.searching.task = Some(cx.spawn(async move |view, cx| {
            let Some(end) = search.await else {
                return;
            };
            // An error means that the tab is closed.
            let _ = view.update(cx, |view, cx| {
                if view.searching.current.load(Ordering::Relaxed) == number {
                    view.searching.selects = end != Searched::Nothing;
                    cx.emit(end);
                }
            });
        }));
    }

    /// The field has gone. A match stays selected until the terminal changes its size.
    pub fn end_search(&mut self) {
        self.stop_search();
        self.searching.selects = false;
        self.shared.model.lock().set_highlight(None);
        self.shared.dirty.store(true, Ordering::Release);
    }

    /// From here on the last search changes nothing.
    pub fn stop_search(&mut self) {
        if self.searching.task.take().is_some() {
            self.searching.current.fetch_add(1, Ordering::Relaxed);
            // What it changes between its last question and here comes before the caller's changes.
            drop(self.shared.model.lock());
        }
    }

    /// Whether there is no scrollback to search.
    pub fn is_alternate(&self) -> bool {
        self.shared.model.lock().is_alternate()
    }

    /// Somebody selects, or the selection has gone.
    pub(super) fn selection_is_no_match(&mut self) {
        self.stop_search();
        self.searching.selects = false;
    }
}

/// None: nobody wants it any more.
fn search(
    shared: &SharedTerminal,
    text: &str,
    direction: SearchDirection,
    is_wanted: &dyn Fn() -> bool,
) -> Option<Searched> {
    let (Some(mut query), marks) = (Query::new(text), Query::new(text)) else {
        return Some(Searched::Nothing);
    };
    let mut model = shared.model.lock();
    if !is_wanted() {
        return None;
    }
    model.set_highlight(marks);
    drop(model);
    shared.dirty.store(true, Ordering::Release);
    let mut progress = Progress::new(direction);
    loop {
        // The session and the window can have the model between two parts.
        let step = shared
            .model
            .lock()
            .search_step(&mut query, progress, is_wanted);
        let end = match step {
            Step::More(next) => {
                progress = next;
                continue;
            }
            Step::Unwanted => return None,
            Step::Nothing => Searched::Nothing,
            Step::Match { wrapped: false } => Searched::Found,
            Step::Match { wrapped: true } => Searched::FoundFromTheOtherEnd,
        };
        shared.dirty.store(true, Ordering::Release);
        return Some(end);
    }
}

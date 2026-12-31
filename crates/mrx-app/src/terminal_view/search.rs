//! Searching the text of the terminal, in the background. The match becomes the selection, but
//! nothing is copied.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gpui_kit::{Context, EventEmitter, Pixels, Task};
use mrx_term::{Progress, Query, SearchDirection, Step, TerminalModel};
use parking_lot::MutexGuard;

use super::{SharedTerminal, TerminalView};

/// Nobody wants the matches of every letter.
pub const TYPING_PAUSE: Duration = Duration::from_millis(150);

/// The search that somebody wants now.
#[derive(Default)]
pub(super) struct Searching {
    /// Its number. A search asks for it right before it changes anything.
    pub(super) current: Arc<AtomicU64>,
    /// Also the pause before it.
    task: Option<Task<()>>,
    /// It is still the pause: what is marked is another text than that of the field.
    is_pause: bool,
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
    /// The text in the field has changed. Its search begins after a pause, unless something stops
    /// it before.
    pub fn search_soon(&mut self, text: String, cx: &mut Context<Self>) {
        self.cancel();
        self.searching.is_pause = true;
        self.searching.task = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(TYPING_PAUSE).await;
            // An error means that the tab is closed.
            let _ = view.update(cx, |view, cx| {
                view.search_for(text, SearchDirection::Older, cx);
            });
        }));
    }

    /// Looks for a new text and marks it everywhere. It begins at what a person has selected, or
    /// at the lower end of what is visible.
    pub fn search_for(&mut self, text: String, direction: SearchDirection, cx: &mut Context<Self>) {
        self.stop_search();
        let mut model = self.shared.model.lock();
        // The new text can be at the same place.
        model.forget_match();
        model.set_highlight(None);
        drop(model);
        self.shared.dirty.store(true, Ordering::Release);
        if !text.is_empty() {
            self.search_on(text, direction, cx);
        }
    }

    /// Goes on from the last match.
    pub fn search_on(&mut self, text: String, direction: SearchDirection, cx: &mut Context<Self>) {
        self.stop_search();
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
                    cx.emit(end);
                }
            });
        }));
    }

    /// The field has gone. The match stays selected.
    pub fn end_search(&mut self) {
        self.stop_search();
        let mut model = self.shared.model.lock();
        model.keep_match();
        model.set_highlight(None);
        self.shared.dirty.store(true, Ordering::Release);
    }

    /// From here on the last search changes nothing.
    pub fn stop_search(&mut self) {
        if self.cancel() {
            self.shared.model.lock().set_highlight(None);
            self.shared.dirty.store(true, Ordering::Release);
        }
    }

    /// The model for the input of a person. Whatever begins with that must take it here: a search
    /// can have it for long, and has to be stopped first.
    pub(super) fn model_for_input(&mut self) -> MutexGuard<'_, TerminalModel> {
        self.stop_search();
        self.shared.model.lock()
    }

    /// Whether it was still the pause.
    fn cancel(&mut self) -> bool {
        if self.searching.task.take().is_some() {
            // First, so that a search with the model lets it go.
            self.searching.current.fetch_add(1, Ordering::Relaxed);
            // What it changes between its last question and here comes before the caller's changes.
            drop(self.shared.model.lock());
        }
        std::mem::take(&mut self.searching.is_pause)
    }

    /// Whether there is no scrollback to search.
    pub fn is_alternate(&self) -> bool {
        self.shared.model.lock().is_alternate()
    }

    /// Whether something of this height at the top would cover the match, and the same for the
    /// bottom.
    pub fn is_match_near(&self, height: Pixels) -> [bool; 2] {
        let Some((first, last)) = self.shared.model.lock().selected_rows() else {
            return [false; 2];
        };
        let row = self.cell.height;
        let below = self.size.rows.saturating_sub(last + 1);
        [first, below].map(|rows| row * f32::from(rows) < height)
    }
}

/// None: nobody wants it any more.
fn search(
    shared: &SharedTerminal,
    text: &str,
    direction: SearchDirection,
    is_wanted: &dyn Fn() -> bool,
) -> Option<Searched> {
    let Some(mut query) = Query::new(text) else {
        return Some(Searched::Nothing);
    };
    let mut model = shared.model.lock();
    if !is_wanted() {
        return None;
    }
    model.set_highlight(Some(query.clone()));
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

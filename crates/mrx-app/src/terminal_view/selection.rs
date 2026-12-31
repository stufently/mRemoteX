//! Selecting text with the left button, and copying it.

use std::sync::atomic::Ordering;

use gpui_kit::{Context, Window};
use mrx_term::SelectionKind;

use super::TerminalView;
use super::mouse::Place;
use crate::clipboard;

/// The left button is held and selects.
#[derive(Clone, Copy)]
pub(super) enum Selecting {
    /// Still in the cell of the press. A hand is never quite still, so this is a click.
    Click,
    Cells,
    /// Whole words or lines: which half of a cell the pointer is over changes nothing.
    Whole,
}

impl TerminalView {
    pub(super) fn select(&mut self, clicks: usize, place: Place) {
        self.selection_is_no_match();
        let (kind, selecting) = match clicks % 3 {
            2 => (SelectionKind::Words, Selecting::Whole),
            0 => (SelectionKind::Lines, Selecting::Whole),
            _ => (SelectionKind::Cells, Selecting::Click),
        };
        self.mouse.selecting = Some(selecting);
        self.mouse.selected = true;
        let Place {
            col,
            row,
            right_half,
        } = place;
        let mut model = self.shared.model.lock();
        model.select(col, row, right_half, kind);
        self.shared.dirty.store(true, Ordering::Release);
    }

    pub(super) fn extend_selection(&mut self, place: Place) {
        let last = self.mouse.last;
        match self.mouse.selecting {
            Some(Selecting::Click) if !last.same_cell(place) => {
                self.mouse.selecting = Some(Selecting::Cells);
            }
            // Without a movement the text may have moved, and the end stays with it.
            Some(Selecting::Cells) if last != place => {}
            Some(Selecting::Whole) if !last.same_cell(place) => {}
            _ => return,
        }
        self.mouse.last = place;
        self.extend_to(place);
    }

    /// The pointer is over other text now.
    pub(super) fn extend_after_scrolling(&mut self) {
        match self.mouse.selecting {
            Some(Selecting::Click) => self.mouse.selecting = Some(Selecting::Cells),
            Some(_) => {}
            None => return,
        }
        self.extend_to(self.mouse.last);
    }

    fn extend_to(&self, place: Place) {
        let mut model = self.shared.model.lock();
        model.extend_selection(place.col, place.row, place.right_half);
        self.shared.dirty.store(true, Ordering::Release);
    }

    pub(super) fn finish_selection(
        &mut self,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_selection(place);
        if self.mouse.selecting.take().is_some() {
            self.copy_selection(window, cx);
        }
    }

    /// Leaves the clipboard alone if nothing is selected.
    pub(super) fn copy_selection(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.shared.model.lock().selected_text();
        if let Some(text) = text {
            clipboard::copy(text, window, cx, |_, _| {});
        }
    }

    pub(super) fn clear_selection(&mut self) {
        self.selection_is_no_match();
        if std::mem::take(&mut self.mouse.selected) {
            self.shared.model.lock().clear_selection();
            self.shared.dirty.store(true, Ordering::Release);
        }
    }
}

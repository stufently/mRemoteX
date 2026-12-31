//! Keeps the size and the drawn copy of the model up to date.

use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use gpui_kit::{Bounds, Context, Pixels, Size, Window};
use mrx_ssh::PtySize;
use mrx_term::GridSize;

use super::grid::fitting_grid;
use super::paint::{self, Metrics};
use super::{GridChanged, HasCopied, TerminalView};

/// A server that copies all the time must not keep the window and the clipboard busy. Of what comes
/// meanwhile the last text counts.
pub const COPY_PAUSE: Duration = Duration::from_millis(250);

impl TerminalView {
    /// A hidden terminal goes on parsing output but does not draw.
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if visible && !self.visible {
            self.refresh();
            cx.notify();
        }
        if !visible {
            self.on_blur(cx);
        }
        self.visible = visible;
    }

    /// Changes the grid here and on the server. A visible terminal does this by
    /// itself when its element changes.
    pub fn resize(&mut self, size: GridSize) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.links.leave();
        self.shared.resize(size);
        if let Some(session) = &self.session {
            session.resize(PtySize {
                cols: size.cols,
                rows: size.rows,
            });
        }
        self.refresh();
    }

    /// Takes over the size that stays for now, and frees what resizing has left in
    /// memory. `false` means that there was nothing to do.
    pub fn settle(&mut self, size: GridSize) -> bool {
        let resized = size != self.size;
        self.resize(size);
        self.shared.model.lock().free_unused() || resized
    }

    /// Takes a new copy of the model.
    pub(super) fn refresh(&mut self) {
        // Before the copy: output that comes later sets the flag again.
        self.shared.dirty.store(false, Ordering::Release);
        let model = self.shared.model.lock();
        let mut screen = model.screen();
        self.links.look(&model);
        drop(model);
        paint::highlight(&mut screen);
        self.last_cursor = screen.cursor.unwrap_or(self.last_cursor);
        self.screen = Rc::new(screen);
    }

    /// Asks for a look at the model in the next frame. This does not draw: an idle
    /// terminal is only checked.
    fn poll(&mut self, window: &Window, cx: &Context<Self>) {
        if self.polling || !self.visible {
            return;
        }
        self.polling = true;
        let view = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            // An error means that the tab is closed.
            let _ = view.update(cx, |view, cx| view.on_frame(window, cx));
        });
    }

    fn on_frame(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.polling = false;
        if !self.visible {
            return;
        }
        if self.shared.dirty.load(Ordering::Acquire) && self.pace.ready(Instant::now()) {
            self.refresh();
            cx.notify();
        }
        self.look_for_copies(cx);
        self.poll(window, cx);
    }

    fn look_for_copies(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let is_due = (self.copied).is_none_or(|last| now.duration_since(last) >= COPY_PAUSE);
        if is_due && !self.shared.copies.is_empty() {
            self.copied = Some(now);
            cx.emit(HasCopied);
        }
    }

    pub(super) fn layout(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Metrics {
        let mut metrics = Metrics::of(window);
        self.origin = bounds.origin;
        metrics.cell = self.fit(bounds.size, metrics.cell, cx);
        self.poll(window, cx);
        metrics
    }

    /// Fits the grid into the area. Gives the cell to draw with: the last good one if
    /// the font could not be measured. A cell without a size would make the smallest
    /// grid and wrap the whole history to it.
    pub(super) fn fit(
        &mut self,
        area: Size<Pixels>,
        cell: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Size<Pixels> {
        if let Some(size) = fitting_grid(area, cell) {
            self.cell = cell;
            if size != self.size {
                self.resize(size);
                cx.emit(GridChanged(size));
            }
        }
        self.cell
    }

    /// The cell where typed text is going to appear.
    pub(super) fn input_cell(&self) -> (u16, u16) {
        let (col, row) = self.screen.cursor.unwrap_or(self.last_cursor);
        (col.min(self.size.cols - 1), row.min(self.size.rows - 1))
    }
}

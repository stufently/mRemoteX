//! A terminal in the window: a bridge from the session, drawing and input.

mod blocks;
mod grid;
mod ime;
mod keys;
mod pace;
mod paint;
mod paste;
mod render;
mod shared;

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use gpui_kit::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, KeyBinding, KeyDownEvent, NoAction,
    Pixels, ScrollDelta, ScrollEvent, Size, Window,
};
use mrx_ssh::{PtySize, SessionHandle};
use mrx_term::{GridSize, InputMode, Screen};

use grid::fitting_grid;
use keys::{KeyAction, key_action};
use pace::Pace;
use paint::Metrics;

use crate::input_order::last_scan_code;

pub use grid::future_grid;
pub use shared::{SharedTerminal, ViewSink};

const KEY_CONTEXT: &str = "Terminal";

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // The root of a window binds these keys to moving the focus and to copying.
    // Bindings run before key listeners, so the terminal takes the keys back.
    cx.bind_keys(
        ["tab", "shift-tab", "ctrl-c"].map(|key| KeyBinding::new(key, NoAction, Some(KEY_CONTEXT))),
    );
}

/// The part of `SessionHandle` that the view needs.
trait Remote {
    fn send(&self, bytes: Vec<u8>);
    fn resize(&self, size: PtySize);
}

impl Remote for SessionHandle {
    fn send(&self, bytes: Vec<u8>) {
        self.send(bytes);
    }

    fn resize(&self, size: PtySize) {
        self.resize(size);
    }
}

/// The element of a visible terminal has got another size.
pub struct GridChanged(pub GridSize);

impl EventEmitter<GridChanged> for TerminalView {}

/// Draws a terminal and sends the input to its session. Dropping the view does
/// not end the session.
pub struct TerminalView {
    shared: Arc<SharedTerminal>,
    session: Box<dyn Remote>,
    focus: FocusHandle,
    visible: bool,
    /// A frame callback is waiting.
    polling: bool,
    pace: Pace,
    /// The model as it was last seen. Drawing uses this copy: the session can hold
    /// the model for a while. What is sent goes by `current_mode`.
    screen: Rc<Screen>,
    size: GridSize,
    cell: Size<Pixels>,
    /// Where the cursor was last visible. Programs that draw their own cursor hide
    /// the real one, and composed text still needs a place.
    last_cursor: (u16, u16),
    /// Text that the input method is still composing.
    preedit: String,
    wheel: Wheel,
    /// The view may be above the last line.
    scrolled_back: bool,
}

impl TerminalView {
    pub fn new(
        shared: Arc<SharedTerminal>,
        session: SessionHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_remote(shared, Box::new(session), cx)
    }

    fn with_remote(
        shared: Arc<SharedTerminal>,
        session: Box<dyn Remote>,
        cx: &mut Context<Self>,
    ) -> Self {
        shared.dirty.store(false, Ordering::Release);
        let model = shared.model.lock();
        let (screen, size) = (model.screen(), model.size());
        drop(model);
        Self {
            shared,
            session,
            focus: cx.focus_handle(),
            visible: true,
            polling: false,
            pace: Pace::default(),
            last_cursor: screen.cursor.unwrap_or_default(),
            screen: Rc::new(screen),
            size,
            cell: Size::default(),
            preedit: String::new(),
            wheel: Wheel::default(),
            scrolled_back: false,
        }
    }

    /// A hidden terminal goes on parsing output but does not draw.
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if visible && !self.visible {
            self.refresh();
            cx.notify();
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
        self.shared.model.lock().resize(size);
        self.session.resize(PtySize {
            cols: size.cols,
            rows: size.rows,
        });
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
    fn refresh(&mut self) {
        // Before the copy: output that comes later sets the flag again.
        self.shared.dirty.store(false, Ordering::Release);
        let screen = self.shared.model.lock().screen();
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
        self.poll(window, cx);
    }

    fn layout(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Metrics {
        let mut metrics = Metrics::of(window);
        metrics.cell = self.fit(bounds.size, metrics.cell, cx);
        self.poll(window, cx);
        metrics
    }

    /// Fits the grid into the area. Gives the cell to draw with: the last good one if
    /// the font could not be measured. A cell without a size would make the smallest
    /// grid and wrap the whole history to it.
    fn fit(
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
    fn input_cell(&self) -> (u16, u16) {
        let (col, row) = self.screen.cursor.unwrap_or(self.last_cursor);
        (col.min(self.size.cols - 1), row.min(self.size.rows - 1))
    }

    /// Sends user input and shows the last lines again.
    fn send(&mut self, bytes: Vec<u8>) {
        self.session.send(bytes);
        if self.scrolled_back {
            self.scrolled_back = false;
            self.wheel = Wheel::default();
            self.scroll(i32::MIN);
        }
    }

    fn scroll(&mut self, lines: i32) {
        self.shared.model.lock().scroll_lines(lines);
        self.shared.dirty.store(true, Ordering::Release);
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (shift, scan_code) = (window.modifiers().shift, last_scan_code());
        match key_action(&event.keystroke, shift, scan_code, self.current_mode()) {
            KeyAction::Send(bytes) => self.send(bytes),
            KeyAction::Paste => self.paste_clipboard(window, cx),
            KeyAction::Pass => return,
        }
        // Otherwise Windows would also turn the key into text.
        cx.stop_propagation();
    }

    fn on_wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let lines = match event.delta {
            ScrollDelta::Lines(delta) => delta.y,
            ScrollDelta::Pixels(delta) => delta.y / self.cell.height,
        };
        let lines = self.wheel.turn(lines);
        if lines != 0 {
            self.scrolled_back |= lines > 0;
            self.scroll(lines);
        }
        cx.stop_propagation();
    }

    /// The mode of this moment. The screen may show an older one, and the mode decides
    /// what a key sends and whether a shell runs a paste at once.
    fn current_mode(&self) -> InputMode {
        self.shared.model.lock().input_mode()
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Collects parts of a line from precise wheels and touchpads.
#[derive(Default)]
struct Wheel {
    rest: f32,
}

impl Wheel {
    /// Whole lines to scroll. Positive is towards older lines.
    fn turn(&mut self, lines: f32) -> i32 {
        let total = self.rest + lines;
        if !total.is_finite() {
            return 0;
        }
        self.rest = total.fract();
        total as i32
    }
}

#[cfg(test)]
mod tests;

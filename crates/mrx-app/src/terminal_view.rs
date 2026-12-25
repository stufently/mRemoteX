//! A terminal in the window: a bridge from the session, drawing and input.

mod blocks;
mod keys;
mod paint;
mod paste;

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent, NoAction,
    Pixels, Point, ScrollDelta, ScrollEvent, Size, UTF16Selection, Window, canvas, div,
};
use mrx_ssh::{PtySize, SessionEvent, SessionHandle, SessionSink};
use mrx_term::{
    GridSize, InputMode, Screen, TerminalModel, encode_paste, paste_needs_confirmation,
};
use parking_lot::Mutex;
use tokio::sync::mpsc;

use keys::{KeyAction, key_action};
use paint::{Cursor, Metrics, Overlay};

use crate::input_order::last_scan_code;

const KEY_CONTEXT: &str = "Terminal";

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // The root of a window binds these keys to moving the focus and to copying.
    // Bindings run before key listeners, so the terminal takes the keys back.
    cx.bind_keys(
        ["tab", "shift-tab", "ctrl-c"].map(|key| KeyBinding::new(key, NoAction, Some(KEY_CONTEXT))),
    );
}

/// A terminal that the session writes to and the window draws.
pub struct SharedTerminal {
    /// The mutex is from `parking_lot` because it is fair from time to time. Under
    /// a flood the session takes the lock again at once, and with the one from std
    /// the window hardly ever gets it.
    pub model: Mutex<TerminalModel>,
    /// The model has changed since the window last looked at it.
    pub dirty: AtomicBool,
}

impl SharedTerminal {
    pub fn new(model: TerminalModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            dirty: AtomicBool::new(false),
        })
    }
}

/// Parses the output of a session into a `SharedTerminal` and passes its events
/// to the window.
pub struct ViewSink {
    shared: Arc<SharedTerminal>,
    events: mpsc::UnboundedSender<SessionEvent>,
}

impl ViewSink {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new(shared: Arc<SharedTerminal>) -> (Self, mpsc::UnboundedReceiver<SessionEvent>) {
        let (events, receiver) = mpsc::unbounded_channel();
        (Self { shared, events }, receiver)
    }
}

impl SessionSink for ViewSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut model = self.shared.model.lock();
        let reply = model.feed(bytes);
        self.shared.dirty.store(true, Ordering::Release);
        reply
    }

    fn on_event(&mut self, event: SessionEvent) {
        // Without a receiver the tab is closed, and nobody needs the event.
        let _ = self.events.send(event);
    }
}

/// Number of whole cells that fit into the area.
pub fn grid_size(width: f32, height: f32, cell_w: f32, cell_h: f32) -> GridSize {
    let count = |length: f32, cell: f32| {
        let count = length / cell;
        // The cast rounds down and limits the number to the range of `u16`.
        if count.is_finite() { count as u16 } else { 0 }
    };
    GridSize::new(count(width, cell_w), count(height, cell_h))
}

/// `None` if the font could not be measured.
fn fitting_grid(area: Size<Pixels>, cell: Size<Pixels>) -> Option<GridSize> {
    let (width, height) = (f32::from(cell.width), f32::from(cell.height));
    let good = |side: f32| side.is_normal() && side > 0.;
    (good(width) && good(height))
        .then(|| grid_size(area.width.into(), area.height.into(), width, height))
}

/// The grid that a terminal in this area is going to have.
pub fn future_grid(area: Size<Pixels>, window: &Window) -> Option<GridSize> {
    fitting_grid(area, Metrics::of(window).cell)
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

    fn overlay(&self, window: &Window) -> Overlay {
        let focused = window.is_window_active() && self.focus.is_focused(window);
        Overlay {
            cursor: if focused {
                Cursor::Block
            } else {
                Cursor::Outline
            },
            preedit: (!self.preedit.is_empty())
                .then(|| (self.preedit.clone().into(), self.input_cell())),
        }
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

    fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.paste_text(text, window, cx);
        }
    }

    /// The mode of this moment. The screen may show an older one, and the mode decides
    /// what a key sends and whether a shell runs a paste at once.
    fn current_mode(&self) -> InputMode {
        self.shared.model.lock().input_mode()
    }

    fn paste_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let mode = self.current_mode();
        if !paste_needs_confirmation(&text, mode) {
            self.send(encode_paste(&text, mode));
            return;
        }
        let view = cx.weak_entity();
        // The view is in use here, and the dialog has to look at the window.
        window.defer(cx, move |window, cx| {
            let pasted = text.clone();
            paste::confirm(&text, window, cx, move |_, cx| {
                // An error means that the tab is closed.
                let _ = view.update(cx, |view, _| {
                    view.send(encode_paste(&pasted, view.current_mode()));
                });
            });
        });
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let painted = view.clone();
        div()
            .id("terminal")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll(cx.listener(Self::on_wheel))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _: &MouseDownEvent, window, cx| view.focus.focus(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, _: &MouseDownEvent, window, cx| {
                    view.focus.focus(window, cx);
                    view.paste_clipboard(window, cx);
                }),
            )
            .child(
                canvas(
                    move |bounds, window, cx| {
                        view.update(cx, |view, cx| view.layout(bounds, window, cx))
                    },
                    move |bounds, metrics, window, cx| {
                        let view = painted.read(cx);
                        let (screen, focus) = (view.screen.clone(), view.focus.clone());
                        let overlay = view.overlay(window);
                        paint::screen(bounds, &metrics, &screen, overlay, window, cx);
                        let input = ElementInputHandler::new(bounds, painted);
                        window.handle_input(&focus, input, cx);
                    },
                )
                .size_full(),
            )
    }
}

/// Text input. The "document" is only the text that is being composed: what is
/// already sent belongs to the program in the terminal.
impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.preedit.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.preedit.is_empty()).then(|| 0..self.preedit.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.preedit.clear();
        cx.notify();
    }

    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.paste_text(text, window, cx);
        }
    }

    /// Typed or composed text is ready.
    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.preedit.is_empty() {
            self.preedit.clear();
            cx.notify();
        }
        if !text.is_empty() {
            self.send(text.as_bytes().to_vec());
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preedit = text.to_owned();
        cx.notify();
    }

    /// Places the window of the input method.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cell = self.input_cell();
        Some(paint::cell_bounds(element.origin, self.cell, cell, 1))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

/// Limits redraws to 60 per second, also on a faster display.
#[derive(Default)]
struct Pace {
    due: Option<Instant>,
}

impl Pace {
    const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
    /// Frames of a 60 Hz display do not come at exact times. The average rate
    /// stays right: `due` never moves by less than `FRAME`.
    const EARLY: Duration = Duration::from_millis(2);

    fn ready(&mut self, now: Instant) -> bool {
        let due = self.due.unwrap_or(now);
        if now + Self::EARLY < due {
            return false;
        }
        self.due = Some(due.max(now) + Self::FRAME);
        true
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

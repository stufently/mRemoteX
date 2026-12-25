//! A terminal in the window: a bridge from the session, drawing and input.

mod blocks;
mod frame;
mod grid;
mod ime;
mod keys;
mod mouse;
mod pace;
mod paint;
mod paste;
mod render;
mod selection;
mod shared;
mod wheel;

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, KeyBinding, KeyDownEvent, NoAction, Pixels,
    Point, Size, Subscription, Window,
};
use mrx_ssh::{PtySize, SessionHandle};
use mrx_term::{GridSize, InputMode, Screen};

use keys::{KeyAction, key_action};
use mouse::Mouse;
use pace::Pace;
use wheel::Wheel;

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
    /// The corner of the first cell in the window.
    origin: Point<Pixels>,
    /// Where the cursor was last visible. Programs that draw their own cursor hide
    /// the real one, and composed text still needs a place.
    last_cursor: (u16, u16),
    /// Text that the input method is still composing.
    preedit: String,
    mouse: Mouse,
    wheel: Wheel,
    /// The view may be above the last line.
    scrolled_back: bool,
    /// Tells when the focus or the whole window is left.
    blur: Option<Subscription>,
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
            origin: Point::default(),
            preedit: String::new(),
            mouse: Mouse::default(),
            wheel: Wheel::default(),
            scrolled_back: false,
            blur: None,
        }
    }

    /// Sends user input and shows the last lines again.
    fn send(&mut self, bytes: Vec<u8>) {
        self.session.send(bytes);
        self.clear_selection();
        if self.scrolled_back {
            self.scrolled_back = false;
            self.wheel = Wheel::default();
            self.scroll(i32::MIN);
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (shift, scan_code) = (window.modifiers().shift, last_scan_code());
        match key_action(&event.keystroke, shift, scan_code, self.current_mode()) {
            KeyAction::Send(bytes) => self.send(bytes),
            KeyAction::Copy => self.copy_selection(window, cx),
            KeyAction::Paste => self.paste_clipboard(window, cx),
            KeyAction::Pass => return,
        }
        // Otherwise Windows would also turn the key into text.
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

#[cfg(test)]
mod tests;

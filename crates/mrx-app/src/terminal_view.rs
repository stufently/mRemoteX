//! A terminal in the window: a bridge from the session, drawing and input.

mod blocks;
mod copies;
mod frame;
mod grid;
mod ime;
mod keys;
mod links;
mod mouse;
mod pace;
mod paint;
mod paste;
mod picture;
mod pictured;
mod place;
mod programs;
mod remote;
mod render;
mod search;
mod selection;
mod shared;
mod sink;
mod wheel;

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, KeyBinding, KeyDownEvent, NoAction, Pixels,
    Point, Size, Subscription, Window,
};
use mrx_term::{GridSize, InputMode, Screen};

use keys::{KeyAction, key_action};
pub use links::LinkClick;
use links::Links;
use mouse::Mouse;
use pace::Pace;
pub use pictured::Pictured;
use wheel::Wheel;

use crate::double_click::Shown;
use crate::input_order::last_scan_code;

#[cfg(test)]
pub use frame::COPY_PAUSE;
pub use grid::future_grid;
pub use programs::REPORT_PAUSE;
pub use remote::{Leave, Reconnect, Remote, Typed};
pub use search::Searched;
#[cfg(test)]
pub use search::TYPING_PAUSE;
pub use shared::SharedTerminal;
pub use sink::ViewSink;

const KEY_CONTEXT: &str = "Terminal";

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // The root of a window binds these keys to moving the focus and to copying.
    // Bindings run before key listeners, so the terminal takes the keys back.
    cx.bind_keys(
        ["tab", "shift-tab", "ctrl-c"].map(|key| KeyBinding::new(key, NoAction, Some(KEY_CONTEXT))),
    );
}

/// The element of a visible terminal has got another size.
pub struct GridChanged(pub GridSize);

impl EventEmitter<GridChanged> for TerminalView {}

/// `SharedTerminal::copies` has something.
pub struct HasCopied;

impl EventEmitter<HasCopied> for TerminalView {}

/// Draws a terminal and sends the input to its session. Dropping the view does
/// not end the session.
pub struct TerminalView {
    shared: Arc<SharedTerminal>,
    /// None: not yet, or not any more. The last output stays on the screen.
    session: Option<Rc<dyn Remote>>,
    /// There is a shell. What is typed earlier would become a part of the login command.
    takes_input: bool,
    inputs: pictured::Inputs,
    /// Since when there is none.
    ended: Shown,
    focus: FocusHandle,
    /// The key that is held was pressed here, and not in a tab that it has closed.
    pressed_here: bool,
    visible: bool,
    /// A frame callback is waiting.
    polling: bool,
    pace: Pace,
    /// The last `HasCopied`.
    copied: Option<Instant>,
    /// The model as it was last seen. Drawing uses this copy: the session can hold
    /// the model for a while. What is sent goes by the model.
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
    links: Links,
    wheel: Wheel,
    searching: search::Searching,
    /// The view may be above the last line.
    scrolled_back: bool,
    /// Tells when the focus or the whole window is left.
    blur: Option<Subscription>,
}

impl TerminalView {
    /// Without a session: `attach` gives it one.
    pub fn new(shared: Arc<SharedTerminal>, cx: &mut Context<Self>) -> Self {
        shared.dirty.store(false, Ordering::Release);
        let model = shared.model.lock();
        let (screen, size) = (model.screen(), model.size());
        drop(model);
        Self {
            shared,
            session: None,
            takes_input: false,
            inputs: Default::default(),
            ended: Shown::now(),
            focus: cx.focus_handle(),
            pressed_here: false,
            visible: true,
            polling: false,
            pace: Pace::default(),
            copied: None,
            last_cursor: screen.cursor.unwrap_or_default(),
            screen: Rc::new(screen),
            size,
            cell: Size::default(),
            origin: Point::default(),
            preedit: String::new(),
            mouse: Mouse::default(),
            links: Links::default(),
            wheel: Wheel::default(),
            searching: Default::default(),
            scrolled_back: false,
            blur: None,
        }
    }

    /// Sends user input and shows the last lines again.
    fn send(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        if self.transmit(bytes) {
            cx.emit(Typed);
        }
        self.clear_selection();
        if self.scrolled_back {
            self.scrolled_back = false;
            self.wheel = Wheel::default();
            self.scroll(i32::MIN);
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed_here |= !event.is_held;
        if !self.pressed_here {
            return cx.stop_propagation();
        }
        let (shift, scan_code) = (window.modifiers().shift, last_scan_code());
        let mode = self.model_for_input().input_mode();
        match key_action(&event.keystroke, shift, scan_code, mode) {
            KeyAction::Send(bytes) if self.session.is_none() => {
                self.on_key_without_session(event, &bytes, cx);
            }
            KeyAction::Send(bytes) if bytes == pictured::CTRL_V && self.ctrl_v(event, cx) => {}
            KeyAction::Send(bytes) => self.send(bytes, cx),
            KeyAction::Copy => self.copy_selection(window, cx),
            KeyAction::Paste => self.paste_clipboard(window, cx),
            KeyAction::Pass => return,
        }
        // Otherwise Windows would also turn the key into text.
        cx.stop_propagation();
    }

    /// The mode of this moment. The screen may show an older one. For keys, buttons and pastes it
    /// comes from `model_for_input`: the wheel alone leaves a search as it is.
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

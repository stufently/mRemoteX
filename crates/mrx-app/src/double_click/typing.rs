//! The windows that ask something, and what is typed or clicked before the user has seen them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::{Cancel, DialogId};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, KeyBinding, KeyDownEvent, NoAction, Subscription, Window, div};

use super::Shown;

const KEY_CONTEXT: &str = "Typing";

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // An action does not tell a press from a key that is held, so `Typing` and `with_enter` take
    // the key.
    cx.bind_keys([
        KeyBinding::new("escape", NoAction, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", NoAction, Some("Typing > Input")),
    ]);
}

/// Like `Shown`, for a question that can come while somebody types for the terminal: each key without
/// a pause before it begins the time anew, and so does each click on "yes". Tab and Enter could press any button.
///
/// A button acts when the key or the mouse comes up, perhaps much later, so what counts is when it
/// went down.
pub struct Typing {
    last: Rc<Cell<Shown>>,
    /// The key that has gone down last, if it was not too early. No other key does anything, whether
    /// it is held or comes up.
    pressed: RefCell<Option<String>>,
    is_unexpected: bool,
    /// None: the question has its answer, or only its first moment counts.
    keys: Cell<Option<Subscription>>,
}

impl Typing {
    /// Call it when the question appears. The user has asked for it, so only "yes" waits.
    pub fn watch(window: &Window, cx: &mut App) -> Rc<Self> {
        Self::with_keys(false, window, cx)
    }

    /// The same for a question that comes by itself: until somebody makes a pause, no key does
    /// anything, not even "no".
    pub fn unexpected(window: &Window, cx: &mut App) -> Rc<Self> {
        Self::with_keys(true, window, cx)
    }

    /// For a window where the user types at once.
    pub fn expected() -> Rc<Self> {
        Self::new(Rc::new(Cell::new(Shown::now())), false, None)
    }

    fn with_keys(is_unexpected: bool, window: &Window, cx: &mut App) -> Rc<Self> {
        let last = Rc::new(Cell::new(Shown::now()));
        let time = last.clone();
        let shown_in = window.window_handle();
        let keys = cx.intercept_keystrokes(move |_, window, cx| {
            if window.window_handle() == shown_in && go_on(&time) && is_unexpected {
                cx.stop_propagation();
            }
        });
        Self::new(last, is_unexpected, Some(keys))
    }

    fn new(last: Rc<Cell<Shown>>, is_unexpected: bool, keys: Option<Subscription>) -> Rc<Self> {
        Rc::new(Self {
            last,
            pressed: RefCell::default(),
            is_unexpected,
            keys: Cell::new(keys),
        })
    }

    /// Call it when the question comes to the screen again. It stays the same `Typing`: what is drawn
    /// already has it too, and a press can come before the next drawing.
    pub fn again(&self) {
        self.last.set(Shown::now());
        self.pressed.take();
    }

    /// Call it when the question has its answer. Its window can still fade away, and the next keys
    /// are for another one.
    pub fn stop(&self) {
        self.keys.take();
    }

    /// Goes around all that can have the keyboard.
    pub fn around(self: &Rc<Self>, content: impl IntoElement) -> Div {
        self.keys_of(self.is_unexpected, content)
    }

    /// Goes around each button that says "yes".
    pub fn yes(self: &Rc<Self>, button: impl IntoElement) -> Div {
        let typing = self.clone();
        self.keys_of(true, button)
            .capture_any_mouse_down(move |_, _, cx| {
                // Without this press the button does nothing when the mouse comes up.
                if go_on(&typing.last) {
                    cx.stop_propagation();
                }
            })
    }

    fn keys_of(self: &Rc<Self>, is_strict: bool, content: impl IntoElement) -> Div {
        let typing = self.clone();
        div()
            .key_context(KEY_CONTEXT)
            .capture_key_down(move |event, window, cx| {
                let counts = typing.counts(event) || !is_strict;
                let is_escape = event.keystroke.key == "escape";
                if !counts || is_escape {
                    window.prevent_default();
                    cx.stop_propagation();
                }
                if is_escape && counts && !event.is_held {
                    window.dispatch_action(Box::new(Cancel), cx);
                }
            })
            .child(content)
    }

    /// Whether the key went down at the right time.
    fn counts(&self, event: &KeyDownEvent) -> bool {
        let key = &event.keystroke.key;
        let mut pressed = self.pressed.borrow_mut();
        if !event.is_held {
            *pressed = (!self.is_too_fresh()).then(|| key.clone());
        }
        pressed.as_ref() == Some(key)
    }

    /// Text can come without a key, from an input method. Gives whether it was meant for something
    /// else.
    pub fn text(&self) -> bool {
        self.is_unexpected && go_on(&self.last)
    }

    pub fn is_too_fresh(&self) -> bool {
        self.last.get().is_too_fresh()
    }
}

/// A window with a `Typing`, for somebody who closes it without an answer.
pub struct Guarded {
    pub dialog: DialogId,
    pub typing: Rc<Typing>,
}

impl Guarded {
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.typing.stop();
        window.close_dialog_by_id(self.dialog, cx);
    }
}

fn go_on(last: &Cell<Shown>) -> bool {
    let goes_on = last.get().is_too_fresh();
    if goes_on {
        last.set(Shown::now());
    }
    goes_on
}

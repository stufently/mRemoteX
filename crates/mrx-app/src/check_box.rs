//! The keys of a check box in a form.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::*;
use gpui_kit::{App, KeyDownEvent, Keystroke, Window};

/// Space ticks the box, and Enter belongs to the form: `submit` gets it, once for each press,
/// and the tick stays as it is on the screen. By itself the box would take Enter as a click.
pub fn with_enter(
    check_box: Checkbox,
    submit: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
) -> Checkbox {
    // Before the listeners of the box, and instead of them.
    check_box
        .capture_key_down(move |event, window, cx| {
            if is_enter(&event.keystroke) {
                window.prevent_default();
                cx.stop_propagation();
                if !event.is_held {
                    submit(event, window, cx);
                }
            }
        })
        .capture_key_up(|event, window, cx| {
            // It would end a Space that is still down, which is a click too.
            if is_enter(&event.keystroke) {
                window.prevent_default();
                cx.stop_propagation();
            }
        })
}

fn is_enter(key: &Keystroke) -> bool {
    key.key == "enter" && !key.modifiers.modified()
}

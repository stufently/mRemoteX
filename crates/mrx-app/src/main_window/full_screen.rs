//! The window without its title and the taskbar: F11, as in browsers and in Windows Terminal.
//! Everything inside stays, because only the system makes the window larger.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::{App, KeyDownEvent, Window};

use crate::strings;

/// Comes before the terminal and every field. Not an action: that does not say whether the key is
/// held, and the window would go back and forth.
pub(super) fn on_key(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.key != "f11" || event.keystroke.modifiers.modified() {
        return;
    }
    cx.stop_propagation();
    if !event.is_held {
        window.toggle_fullscreen();
    }
}

/// The title with its buttons is gone, so the mouse needs another way back. None: it is there.
pub(super) fn exit_button(window: &Window) -> Option<Button> {
    window.is_fullscreen().then(|| {
        Button::new("exit-full-screen")
            .ghost()
            .xsmall()
            .icon(IconName::Minimize)
            .tooltip(strings::EXIT_FULL_SCREEN)
            .accessibility_label(strings::EXIT_FULL_SCREEN)
            .on_click(|_, window, _| {
                // The second click of a double click can come after the window has changed.
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
            })
    })
}

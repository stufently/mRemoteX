//! When a window may come by itself, with nobody typing anywhere.

use gpui_kit::{App, WeakFocusHandle, Window};

/// Who had the keyboard at the last look.
#[derive(Default)]
pub struct Calm(Option<WeakFocusHandle>);

impl Calm {
    /// Whether the keyboard has stayed where it was since the last look, and that is not a field.
    /// The last frame alone does not know a field that has just got the keyboard, and the focus
    /// alone can be with a field that has gone from the screen.
    pub fn look(&mut self, window: &Window, cx: &App) -> bool {
        let focused = window.focused(cx).map(|handle| handle.downgrade());
        let stayed = self.0 == focused;
        self.0 = focused;
        let contexts = window.context_stack();
        stayed && !contexts.iter().any(|context| context.contains("Input"))
    }
}

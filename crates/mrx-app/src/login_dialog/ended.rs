//! A question whose login is over. It has no fields any more, only a button to close it.

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};

use super::{LoginDialog, Opened};
use crate::double_click::Typing;
use crate::strings;

impl Opened {
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        window.close_dialog_by_id(self.dialog, cx);
    }

    /// Nobody waits for the answer any more. The dialog stays until the user closes it: the
    /// rest of a password must not go to what is behind.
    pub fn end(&self, window: &mut Window, cx: &mut App) {
        self.view.update(cx, |view, cx| view.end(window, cx));
    }

    /// What is in the first field.
    #[cfg(test)]
    pub fn typed(&self, cx: &App) -> String {
        self.view.read(cx).inputs[0].read(cx).text().to_string()
    }
}

impl LoginDialog {
    fn end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.typing = Typing::expected();
        self.clear(window, cx);
        // Not to the button: a password can have a space.
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.typing.is_too_fresh() {
            self.cancel(window, cx);
        }
    }

    /// Without a field and without a button that has the keyboard.
    pub(super) fn after_the_end(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        v_flex()
            .track_focus(&self.focus)
            .gap_3()
            .text_sm()
            .child(self.lines())
            .child(Label::new(strings::LOGIN_ENDED).id("login-ended"))
            .child(
                h_flex().justify_end().child(
                    Button::new("login-close")
                        .label(strings::CLOSE)
                        .on_click(cx.listener(|view, _, window, cx| view.close(window, cx))),
                ),
            )
    }
}

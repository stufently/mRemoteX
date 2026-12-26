//! How the dialogs of the master password look.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FocusHandle, Window};

use super::{Kind, MasterDialog, Page};
use crate::strings;

impl Render for MasterDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let error = self
            .error
            .clone()
            .map(|error| Label::new(error).id("master-error").text_color(danger));
        let content = match &self.page {
            Page::Looking => {
                v_flex()
                    .gap_3()
                    .child(footer().child(cancel(&self.refusal, false, cx)))
            }
            Page::Question(extra) => self.question(extra, cx),
            Page::Passwords => self.passwords(cx),
        };
        v_flex()
            .w_full()
            .gap_3()
            .text_sm()
            .children(error)
            .child(content)
    }
}

impl MasterDialog {
    fn passwords(&self, cx: &Context<Self>) -> Div {
        let busy = self.is_busy(cx);
        let fields = self.fields().into_iter().map(|(id, label, field)| {
            v_flex()
                .gap_1()
                .child(Label::new(label).id((id, 1_usize)).text_xs())
                .child(Input::new(field).id(id).aria_label(label).disabled(busy))
        });
        let text = match self.kind {
            Kind::TurnOn | Kind::Change => strings::PASSWORD_RULE,
            Kind::TurnOff => strings::TURNING_OFF,
        };
        v_flex()
            .gap_3()
            .child(texts("master-text", [text]))
            .children(fields)
            .child(
                footer().child(cancel(&self.refusal, busy, cx)).child(
                    Button::new("master-submit")
                        .loading(busy)
                        .label(match busy {
                            true => strings::CHANGING_MASTER,
                            false => strings::master_command(self.kind),
                        })
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                ),
            )
    }
}

/// The first button. It changes nothing.
pub(super) fn cancel(focus: &FocusHandle, busy: bool, cx: &Context<MasterDialog>) -> Button {
    Button::new("master-cancel")
        .primary()
        .track_focus(focus)
        .disabled(busy)
        .label(strings::CANCEL)
        .on_click(cx.listener(|this, _, window, cx| {
            // A button that looks disabled can still have the keyboard.
            if !this.is_busy(cx) {
                this.close(window, cx);
            }
        }))
}

pub(super) fn footer() -> Div {
    h_flex().flex_wrap().gap_2().justify_end()
}

pub(super) fn texts<const N: usize>(id: &'static str, texts: [&'static str; N]) -> Div {
    let texts = texts.into_iter().enumerate();
    v_flex()
        .gap_2()
        .children(texts.map(|(index, text)| Label::new(text).id((id, index))))
}

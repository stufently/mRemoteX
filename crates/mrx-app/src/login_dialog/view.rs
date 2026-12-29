//! How a question of a login looks.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, ElementId, SharedString, Window, div};

use super::{LoginDialog, Offer};
use crate::check_box::with_enter;
use crate::strings;

/// The first field has a name of its own.
fn field_id(index: usize) -> ElementId {
    match index {
        0 => "login-answer".into(),
        index => ("login-answer", index).into(),
    }
}

impl LoginDialog {
    fn offer(&self, offer: &Offer, cx: &Context<Self>) -> impl IntoElement + use<> {
        v_flex()
            .gap_1()
            .child(with_enter(
                Checkbox::new("login-save")
                    .label(offer.label)
                    .checked(self.save)
                    .on_click(cx.listener(|view, checked: &bool, _, cx| {
                        view.save = *checked;
                        cx.notify();
                    })),
                cx.listener(|view, _, window, cx| view.submit(window, cx)),
            ))
            .children(offer.note.clone().map(|note| {
                Label::new(note)
                    .id("login-save-note")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
            }))
    }
}

impl LoginDialog {
    pub(super) fn lines(&self) -> impl IntoElement + use<> {
        let lines = self.form.lines.iter().enumerate();
        v_flex()
            .gap_1()
            .children(lines.map(|(index, line)| Label::new(line.clone()).id(("login-line", index))))
    }
}

impl Render for LoginDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.ended {
            return self.typing.around(self.after_the_end(cx));
        }
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let fields = self.form.fields.iter().zip(&self.inputs).enumerate();
        let form = v_flex()
            .gap_3()
            .text_sm()
            .child(self.lines())
            .children(
                self.form
                    .problem
                    .map(|problem| Label::new(problem).id("login-problem").text_color(danger)),
            )
            .children(fields.map(|(index, (field, input))| {
                let label = SharedString::from(field.label.clone());
                v_flex()
                    .gap_1()
                    .child(
                        Label::new(label.clone())
                            .id(("login-label", index))
                            .text_xs()
                            .text_color(muted),
                    )
                    .child(with_enter(
                        div().child(Input::new(input).id(field_id(index)).aria_label(label)),
                        cx.listener(move |view, _, window, cx| view.enter(index, window, cx)),
                    ))
            }))
            .children(self.form.offer.as_ref().map(|offer| self.offer(offer, cx)))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("login-cancel")
                            .label(strings::CANCEL)
                            .on_click(cx.listener(|view, _, window, cx| view.cancel(window, cx))),
                    )
                    .child(
                        self.typing.yes(
                            Button::new("login-submit")
                                .primary()
                                .label(strings::CONTINUE)
                                .on_click(
                                    cx.listener(|view, _, window, cx| view.submit(window, cx)),
                                ),
                        ),
                    ),
            );
        self.typing.around(form)
    }
}

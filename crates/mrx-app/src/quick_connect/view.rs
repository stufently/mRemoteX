//! How the login of a quick connection looks.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};

use super::QuickLogin;
use crate::check_box::with_enter;
use crate::strings;

impl Render for QuickLogin {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let field = |id: &'static str, label: &'static str, state: &Entity<InputState>| {
            v_flex()
                .gap_1()
                .child(Label::new(label).id(label).text_xs().text_color(muted))
                .child(Input::new(state).id(id).aria_label(label))
        };
        v_flex()
            .gap_3()
            .text_sm()
            .child(field("quick-user", strings::USER, &self.user))
            .child(field("quick-key", strings::KEY_FILE, &self.key_file))
            .child(field("quick-secret", strings::SECRET, &self.secret))
            .child(
                v_flex()
                    .gap_1()
                    .child(with_enter(
                        Checkbox::new("quick-save")
                            .label(strings::SAVE_TO_TREE)
                            .checked(self.to_tree)
                            .on_click(cx.listener(|form, checked: &bool, _, cx| {
                                form.to_tree = *checked;
                                cx.notify();
                            })),
                        cx.listener(|form, _, window, cx| form.connect(window, cx)),
                    ))
                    .child(
                        Label::new(strings::SAVE_TO_TREE_TEXT)
                            .id("quick-save-text")
                            .text_xs()
                            .text_color(muted),
                    ),
            )
            .children(
                self.problem
                    .clone()
                    .map(|problem| Label::new(problem).id("quick-problem").text_color(danger)),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("quick-cancel")
                            .label(strings::CANCEL)
                            .on_click(cx.listener(|form, _, window, cx| form.close(window, cx))),
                    )
                    .child(
                        Button::new("quick-connect")
                            .primary()
                            .label(strings::CONNECT)
                            .on_click(cx.listener(|form, _, window, cx| form.connect(window, cx))),
                    ),
            )
    }
}

//! How the window looks before its data is open.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, Window, div, px};

use super::question::Question;
use super::{StartScreen, Unlock};
use crate::strings;

impl Render for Unlock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.screen {
            StartScreen::Loading => Label::new(strings::opening_data(&self.folder))
                .id("loading")
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
            &StartScreen::Locked { wrong, busy } => {
                self.password_box(wrong, busy, cx).into_any_element()
            }
            StartScreen::Question(question) => self.question(question, cx),
        };
        div()
            .id("start-screen")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .items_center()
            .child(div().flex_1())
            .child(content)
            .child(div().flex_1())
    }
}

impl Unlock {
    fn password_box(&self, wrong: bool, busy: bool, cx: &Context<Self>) -> Div {
        let danger = cx.theme().danger;
        let error = wrong.then(|| strings::WRONG_PASSWORD.into());
        let errors = error.into_iter().chain(self.note.clone()).enumerate();
        column()
            .child(title(strings::LOCKED))
            .child(
                Label::new(strings::MASTER_PASSWORD)
                    .id("master-label")
                    .text_xs(),
            )
            .child(
                Input::new(&self.password)
                    .id("master-password")
                    .aria_label(strings::MASTER_PASSWORD)
                    .disabled(busy),
            )
            .children(errors.map(|(index, error)| {
                Label::new(error)
                    .id(("unlock-error", index))
                    .text_color(danger)
            }))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("unlock")
                            .primary()
                            .loading(busy)
                            .label(if busy {
                                strings::UNLOCKING
                            } else {
                                strings::UNLOCK
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.unlock(window, cx))),
                    )
                    .child(
                        Button::new("forgot")
                            .link()
                            .disabled(busy)
                            .label(strings::FORGOT_PASSWORD)
                            .on_click(cx.listener(|this, _, window, cx| this.forgot(window, cx))),
                    ),
            )
    }

    fn question(&self, question: &Question, cx: &Context<Self>) -> AnyElement {
        let danger = cx.theme().danger;
        let refusal = match question.back {
            Some(_) => strings::CANCEL,
            None => strings::CLOSE,
        };
        let choices = question.choices.iter().enumerate().map(|(index, choice)| {
            Button::new(choice.id).label(choice.label).on_click(
                cx.listener(move |this, _, window, cx| this.choose_from(index, window, cx)),
            )
        });
        column()
            .child(title(question.title))
            .children(
                self.note
                    .clone()
                    .map(|note| Label::new(note).id("note").text_color(danger)),
            )
            .child(Label::new(question.text.clone()).id("question"))
            .children((!question.files.is_empty()).then(|| {
                let files = question.files.iter().enumerate();
                v_flex()
                    .pl_4()
                    .children(files.map(|(index, file)| Label::new(file).id(("file", index))))
            }))
            .children(
                question
                    .advice
                    .iter()
                    .enumerate()
                    .map(|(index, advice)| Label::new(advice.clone()).id(("advice", index))),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("refuse")
                            .primary()
                            .track_focus(&self.refusal)
                            .label(refusal)
                            .on_click(cx.listener(|this, _, window, cx| this.refuse(window, cx))),
                    )
                    .children(choices),
            )
            .into_any_element()
    }

    fn refuse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let StartScreen::Question(question) = &mut self.screen else {
            return;
        };
        match question.back.take() {
            None => window.remove_window(),
            Some(back) => {
                self.screen = StartScreen::Loading;
                self.send(back, window, cx);
            }
        }
    }

    fn choose_from(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // The second click of a double click must not answer what has just come.
        if self.shown.is_too_fresh() {
            return;
        }
        if let StartScreen::Question(question) = &mut self.screen
            && index < question.choices.len()
        {
            let choice = question.choices.swap_remove(index);
            self.screen = StartScreen::Loading;
            self.send(choice.answer, window, cx);
        }
    }
}

fn column() -> Div {
    v_flex().w_full().max_w(px(560.)).gap_3().text_sm()
}

fn title(text: impl Into<SharedString>) -> impl IntoElement {
    Label::new(text).id("title").text_lg()
}

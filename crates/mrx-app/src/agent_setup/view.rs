//! How the window looks. Enter never writes: only a press on the button itself does.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, TestSupportExt as _, Window, div};

use super::page::turn_page;
use super::room::{Room, room};
use super::row::RowText;
use super::{AgentSetup, Busy};
use crate::check_box::with_enter;
use crate::{scrollbar, strings};

impl Render for AgentSetup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = (0..)
            .zip(&self.rows)
            .map(|(index, row)| self.row(index, row, cx))
            .collect();
        let is_empty = self.shown.is_some() && rows.is_empty();
        let has_shown = self.shown.is_some();
        let has_notice = self.busy.is_some() || self.problem.is_some();
        let Room { most_rows, is_low } = room(window, has_notice);
        let text = || Label::new(strings::SETUP_TEXT).id("setup-text");
        let content = v_flex()
            .gap_3()
            // The scrollbar lies over it.
            .pr(Scrollbar::width())
            .children(self.outcomes(cx))
            .children((!is_low).then(text))
            .child(self.head(cx))
            .children(rows)
            .children(is_empty.then(|| Label::new(strings::NO_AGENTS).id("setup-empty")))
            .children(has_shown.then(|| self.folder_form(cx)))
            .children(is_low.then(text));
        let content = v_flex().relative().min_h_0().child(
            div()
                .id("setup-content")
                .test_support()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(content),
        );
        let content = scrollbar::always(content, &self.scroll);
        // Only the agents get lower if there is too little room: everything around them may shrink
        // (`min_h_0`), and everything beside them may not.
        let content = v_flex()
            .min_h_0()
            .gap_3()
            .child(content)
            .children(has_shown.then(|| self.changes_box(most_rows, cx).flex_shrink_0()));
        let scroll = self.scroll.clone();
        let form = v_flex()
            .id("agent-setup")
            .test_support()
            .track_focus(&self.focus)
            // The list of the changes takes these keys itself while it has the keyboard.
            .on_key_down(move |event, _, cx| {
                if turn_page(&scroll, event) {
                    cx.stop_propagation();
                    cx.refresh_windows();
                }
            })
            .w_full()
            .min_h_0()
            .gap_3()
            .text_sm()
            .child(content)
            .children(self.busy.map(|busy| {
                Label::new(match busy {
                    Busy::Looking => strings::LOOKING_FOR_AGENTS,
                    Busy::Writing => strings::WRITING_SETTINGS,
                })
                .id("setup-progress")
                .flex_shrink_0()
            }))
            .children(self.problem.clone().map(|problem| {
                Label::new(problem)
                    .id("setup-problem")
                    .flex_shrink_0()
                    .text_color(cx.theme().danger)
            }))
            .child(self.buttons(cx).flex_shrink_0());
        self.typing.around(form).flex().flex_col().min_h_0()
    }
}

impl AgentSetup {
    fn row(&self, index: usize, row: &RowText, cx: &Context<Self>) -> Div {
        let (muted, warning) = (cx.theme().muted_foreground, cx.theme().warning);
        let check_box = Checkbox::new(("setup-row", index))
            .label(row.title.clone())
            .checked(row.is_chosen || row.is_done)
            .disabled(!row.can_choose || self.busy.is_some())
            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                this.choose_row(index, *checked, cx);
            }));
        let places = row.places.iter().enumerate().map(|(place, text)| {
            Label::new(text.clone())
                .id(("setup-place", index * 10 + place))
                .text_xs()
                .text_color(muted)
        });
        let notes = row.notes.iter().enumerate().map(|(note, text)| {
            Label::new(text.text.clone())
                .id(("setup-note", index * 10 + note))
                .text_xs()
                .text_color(if text.is_warning { warning } else { muted })
        });
        v_flex()
            .gap_1()
            .child(with_enter(check_box, |_, _, _| {}))
            .child(v_flex().pl_6().gap_1().children(places).children(notes))
    }

    fn changes_box(&self, most_rows: usize, cx: &Context<Self>) -> Div {
        let content = match self.changes.is_empty() {
            true => Label::new(strings::NOTHING_CHANGES)
                .id("setup-nothing")
                .into_any_element(),
            false => self.changes.render_low(most_rows, cx).into_any_element(),
        };
        v_flex()
            .gap_1()
            .child(
                Label::new(strings::SETUP_CHANGES)
                    .id("setup-changes-label")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(content)
    }

    fn buttons(&self, cx: &Context<Self>) -> Div {
        let close = Button::new("setup-close")
            .label(strings::CLOSE)
            .disabled(self.busy == Some(Busy::Writing))
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
        let look = Button::new("setup-look")
            .label(strings::LOOK_AGAIN)
            .disabled(self.busy.is_some())
            .on_click(cx.listener(|this, _, window, cx| {
                this.outcomes.clear();
                this.look(window, cx);
            }));
        let write = self.shown.is_some().then(|| {
            let button = Button::new("setup-write")
                .primary()
                .label(strings::setup_button(self.goal, self.files))
                .disabled(self.busy.is_some() || self.files == 0)
                .on_click(cx.listener(|this, _, window, cx| this.apply(window, cx)));
            self.typing.yes(button)
        });
        h_flex()
            .justify_end()
            .gap_2()
            .child(close)
            .child(look)
            .children(write)
    }
}

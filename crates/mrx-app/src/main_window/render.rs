//! How the window looks.

mod load_test;
mod saving;
mod side;
mod start;
mod tab_bar;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Hsla, SharedString, Window, div, px};

use super::MainWindow;
use super::stage::Stage;
use crate::session_tab::{SessionTab, TabState};
use crate::{settings, strings};
use saving::Line;

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.hold_active_tab();
        if let Stage::Starting(unlock) = &self.stage {
            let theme = cx.theme();
            // Nothing of the data, and no title that names a server.
            return div()
                .size_full()
                .bg(theme.background)
                .text_color(theme.foreground)
                .child(unlock.clone())
                .into_any_element();
        }
        let has_tabs = self.tabs.active().is_some();
        let theme = cx.theme();
        let (background, foreground) = (theme.background, theme.foreground);
        let sessions = v_flex()
            .size_full()
            .min_w_0()
            // The border that the user can move reaches so far into it.
            .pl_1()
            .child(
                v_flex()
                    .p_2()
                    .gap_2()
                    .child(self.form.clone())
                    .children(self.load_test.then(|| self.load_test_row(cx)))
                    .when(has_tabs, |this| this.children(self.problems(cx))),
            )
            .children(self.tabs.active().map(|active| self.tab_bar(active, cx)))
            .child(match self.tabs.active_tab() {
                Some(tab) => session(tab, cx),
                None => self.start(cx).into_any_element(),
            })
            .child(self.status_bar(cx));
        div()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .child(self.with_side(sessions))
            .into_any_element()
    }
}

impl MainWindow {
    /// Everything that keeps the program from doing what the user wants.
    fn problems(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let danger = cx.theme().danger;
        let unusable = match &self.stage {
            Stage::Open {
                keys: Err(reason), ..
            } => Some(reason),
            Stage::Open { .. } | Stage::Starting(_) => None,
        };
        let texts = [unusable, self.problem.as_ref()];
        texts
            .into_iter()
            .flatten()
            .map(|text| Line {
                text: text.clone(),
                color: danger,
                frame: danger,
                buttons: Vec::new(),
            })
            .chain(self.saving(cx))
            .enumerate()
            .map(|(index, line)| line.show(index))
            .collect()
    }

    fn status_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let memory = match &self.memory {
            Ok(memory) => strings::memory(memory.private_bytes, memory.working_set),
            Err(error) => strings::memory_unknown(error),
        };
        let flood = self.flood.as_ref().map(|flood| {
            let flood = flood.report();
            let measured = flood.memory_after.is_some();
            strings::flood_status(flood.running, flood.seconds, flood.bytes, measured)
        });
        h_flex()
            .flex_shrink_0()
            .gap_4()
            .px_2()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .child(memory)
            .child(strings::tabs_and_grid(self.tabs.len(), self.grid))
            .children(flood)
            .children((!self.keys_in_order).then_some(strings::KEY_ORDER_OFF))
            .child(div().flex_1())
            .child(
                Button::new("settings")
                    .xsmall()
                    .ghost()
                    .label(strings::OPEN_SETTINGS)
                    .on_click(cx.listener(|main, _, window, cx| {
                        if let Some(workspace) = main.stage.workspace().cloned() {
                            settings::open_dialog(workspace, window, cx);
                        }
                    })),
            )
    }
}

/// The terminal under a line that says how the session is doing.
fn session(tab: &SessionTab, cx: &Context<MainWindow>) -> AnyElement {
    let state: SharedString = match &tab.state {
        TabState::Connecting => strings::CONNECTING.into(),
        TabState::Connected => strings::CONNECTED.into(),
        TabState::Ended(reason) => reason.clone(),
    };
    let color = state_color(tab, cx);
    let line = state_line(color)
        .child(
            div()
                .flex_shrink_0()
                .max_w(px(400.))
                .truncate()
                .child(strings::address(&tab.host)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(tab.is_over(), |this| this.text_color(color))
                .child(state),
        );
    v_flex()
        .flex_1()
        .min_h_0()
        .child(line)
        .child(div().flex_1().min_h_0().child(tab.view.clone()))
        .into_any_element()
}

/// The line over a terminal, still without its texts.
fn state_line(color: Hsla) -> Div {
    h_flex()
        .flex_shrink_0()
        .gap_2()
        .px_2()
        .py_1()
        .text_sm()
        .child(dot(color))
}

fn state_color(tab: &SessionTab, cx: &Context<MainWindow>) -> Hsla {
    let theme = cx.theme();
    match tab.state {
        TabState::Connecting => theme.warning,
        TabState::Connected => theme.success,
        TabState::Ended(_) => theme.danger,
    }
}

fn dot(color: Hsla) -> impl IntoElement {
    div().flex_shrink_0().size_2().rounded_full().bg(color)
}

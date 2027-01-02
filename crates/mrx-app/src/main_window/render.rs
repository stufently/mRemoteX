//! How the window looks.

mod all_tabs;
mod clipboard_bar;
mod load_test;
mod picture;
mod saving;
mod session;
mod side;
mod start;
mod tab_bar;
mod waiting;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, TestSupportExt as _, Window, div};

use super::MainWindow;
use super::full_screen;
use super::stage::Stage;
use crate::open_address::in_one_line;
use crate::{readable, settings, strings};
use saving::Line;
use session::session;

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.hold_active_tab();
        if let Stage::Starting(unlock) = &self.stage {
            let theme = cx.theme();
            // Nothing of the data, and no title that names a server.
            return div()
                .size_full()
                .bg(theme.colors.list)
                .text_color(theme.foreground)
                .capture_key_down(full_screen::on_key)
                .relative()
                .child(unlock.clone())
                .children(
                    full_screen::exit_button(window)
                        .map(|button| div().absolute().top_2().right_2().child(button)),
                )
                .into_any_element();
        }
        let has_tabs = self.tabs.active().is_some();
        // Without tabs the line lies over the place of the terminal if it goes with the first one.
        let (above, over) = match has_tabs || self.load_test {
            true => (self.above_tabs(window, cx), None),
            false => (None, self.above_tabs(window, cx)),
        };
        let theme = cx.theme();
        let (background, foreground) = (theme.colors.list, theme.foreground);
        let sessions = v_flex()
            .size_full()
            .min_w_0()
            // The border that the user can move reaches so far into it.
            .when(!settings::current(cx).side_hidden, |this| this.pl_1())
            .children(above)
            .children(
                self.tabs
                    .active()
                    .map(|active| self.tab_bar(active, window, cx)),
            )
            .child(match self.tabs.active_tab() {
                Some(tab) => session(self, tab, cx),
                None => self.start(over, cx).into_any_element(),
            })
            .child(self.status_bar(cx));
        div()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .capture_key_down(full_screen::on_key)
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .on_action(cx.listener(Self::next_agent))
            .on_action(cx.listener(Self::find_in_terminal))
            .on_action(cx.listener(Self::open_quick_line))
            .on_action(cx.listener(Self::toggle_side))
            .child(self.with_side(sessions, window, cx))
            .into_any_element()
    }
}

impl MainWindow {
    /// The line for a quick connection, and with tabs what is wrong. None: no room is needed.
    fn above_tabs(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let has_tabs = self.tabs.active().is_some();
        let line = self.has_quick_line().then(|| {
            h_flex()
                .gap_2()
                // With tabs it is next to them.
                .children((!has_tabs).then(|| self.show_side_button(cx)).flatten())
                .child(div().flex_1().min_w_0().child(self.form.clone()))
                .children(
                    (!has_tabs)
                        .then(|| full_screen::exit_button(window))
                        .flatten(),
                )
        });
        let problems = match has_tabs {
            true => self.problems(cx),
            false => Vec::new(),
        };
        let is_needed = line.is_some() || !problems.is_empty();
        is_needed.then(|| {
            v_flex()
                .p_2()
                .gap_2()
                .children(line)
                .children(self.load_test.then(|| self.load_test_row(cx)))
                .children(problems)
        })
    }

    /// Everything that keeps the program from doing what the user wants.
    fn problems(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let danger = cx.theme().danger;
        let unusable = match &self.stage {
            Stage::Open {
                keys: Err(reason), ..
            } => Some(reason),
            Stage::Open { .. } | Stage::Starting(_) => None,
        };
        let texts = [
            unusable,
            self.problem.as_ref(),
            self.address_problem.as_ref(),
        ];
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

    /// For testers.
    fn numbers(&self) -> String {
        let memory = match &self.memory {
            Ok(memory) => strings::memory(memory.private_bytes, memory.working_set),
            Err(error) => strings::memory_unknown(error),
        };
        strings::numbers(&memory, self.tabs.len(), self.grid)
    }

    fn status_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let numbers = self
            .load_test
            .then(|| readable::text("status-numbers", self.numbers()).test_support());
        let flood = self.flood.as_ref().map(|flood| {
            let flood = flood.report();
            let measured = flood.memory_after.is_some();
            strings::flood_status(flood.running, flood.seconds, flood.bytes, measured)
        });
        let active = self.tabs.active_tab();
        let link = active.and_then(|tab| {
            let view = tab.view.read(cx);
            let (address, click) = (view.link_address()?, view.link_click()?);
            Some((in_one_line(address), strings::link_click(click)))
        });
        let has_link = link.is_some();
        h_flex()
            .flex_shrink_0()
            .gap_4()
            .px_2()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            // In the place of everything else: a cut address says less than it seems.
            .children(link.map(|(address, click)| {
                let click = readable::text("link-click", click).flex_shrink_0();
                let address = readable::line("link-address", address).flex_1();
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(click.test_support())
                    .child(address.test_support())
            }))
            .when(!has_link, |this| {
                this.children(numbers)
                    .children(flood)
                    .children((!self.keys_in_order).then_some(strings::KEY_ORDER_OFF))
                    .child(div().flex_1())
            })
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

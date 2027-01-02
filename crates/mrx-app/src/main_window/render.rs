//! How the window looks.

mod clipboard_bar;
mod load_test;
mod saving;
mod session;
mod side;
mod start;
mod tab_bar;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, TestSupportExt as _, Window, div};

use super::MainWindow;
use super::stage::Stage;
use crate::open_address::in_one_line;
use crate::{readable, settings, strings};
use saving::Line;
use session::session;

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
                Some(tab) => session(self, tab, cx),
                None => self.start(cx).into_any_element(),
            })
            .child(self.status_bar(cx));
        div()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .on_action(cx.listener(Self::next_agent))
            .on_action(cx.listener(Self::find_in_terminal))
            .child(self.with_side(sessions, cx))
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
        let link = active.and_then(|tab| tab.view.read(cx).link_address().map(in_one_line));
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
            .children(link.map(|link| readable::line("link-address", link).flex_1().test_support()))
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

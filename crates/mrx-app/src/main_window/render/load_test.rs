//! The buttons of the load test.

use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, div};

use super::super::MainWindow;
use crate::strings;

impl MainWindow {
    pub(super) fn load_test_row(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (can_fill, can_flood) = (self.can_fill(), self.can_flood());
        let main = cx.weak_entity();
        h_flex()
            .gap_2()
            .child(
                Button::new("load-test")
                    .small()
                    .label(strings::LOAD_TEST)
                    .dropdown_caret(true)
                    .dropdown_menu(move |menu, _, _| {
                        let (fill, flood) = (main.clone(), main.clone());
                        menu.item(
                            PopupMenuItem::new(strings::FILL_SCROLLBACK)
                                .disabled(!can_fill)
                                .on_click(move |_, _, cx| {
                                    let _ = fill.update(cx, |main, _| main.fill_scrollback());
                                }),
                        )
                        .item(
                            PopupMenuItem::new(strings::FLOOD)
                                .disabled(!can_flood)
                                .on_click(move |_, _, cx| {
                                    let _ = flood.update(cx, |main, cx| main.start_flood(cx));
                                }),
                        )
                    }),
            )
            .child(
                Button::new("copy-report")
                    .small()
                    .label(strings::COPY_REPORT)
                    .on_click(cx.listener(|main, _, window, cx| main.copy_report(window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(strings::LOAD_TEST_WARNING),
            )
    }
}

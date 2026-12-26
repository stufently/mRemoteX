//! The window without tabs.

use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Rems, SharedString, canvas, div, rems};

use super::super::MainWindow;
use super::super::known_keys::KnownKeys;
use super::state_line;
use crate::{strings, terminal_view};

/// The height of a `TabBar` of the usual size and look.
const TAB_BAR_HEIGHT: Rems = rems(2.);

impl MainWindow {
    /// The window without tabs. The terminal area is there already, only invisible: the
    /// first session needs its size. The messages lie above it, so that they do not
    /// change this size when they go.
    pub(super) fn start(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let main = cx.entity();
        let area = canvas(
            move |bounds, window, cx| {
                if let Some(grid) = terminal_view::future_grid(bounds.size, window) {
                    cx.defer(move |cx| {
                        main.update(cx, |main, cx| main.future_grid_changed(grid, cx));
                    });
                }
            },
            |_, _, _, _| {},
        );
        let hint = div()
            .flex_1()
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child(div().max_w_full().text_center().child(self.hint()));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .size_full()
                    .invisible()
                    .child(div().flex_shrink_0().h(TAB_BAR_HEIGHT))
                    .child(state_line(cx.theme().foreground).child(strings::CONNECTING))
                    .child(div().flex_1().min_h_0().child(area.size_full())),
            )
            .child(
                v_flex()
                    .absolute()
                    .inset_0()
                    .child(v_flex().px_2().gap_2().children(self.problems(cx)))
                    .child(hint),
            )
    }

    /// What to do first, or why it is not possible yet.
    pub(in crate::main_window) fn hint(&self) -> SharedString {
        match &self.keys {
            KnownKeys::Loading(folder) => strings::opening_data(folder).into(),
            _ => strings::START_HINT.into(),
        }
    }
}

//! The window without tabs.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, Div, Rems, canvas, div, rems};

use super::super::MainWindow;
use super::session::state_line;
use crate::{strings, terminal_view};

/// The height of a `TabBar` of the usual size and look.
const TAB_BAR_HEIGHT: Rems = rems(2.);

impl MainWindow {
    /// The window without tabs. The terminal area is there already, only invisible: the
    /// first session needs its size. The messages lie above it, so that they do not
    /// change this size when they go. So does `over`, which goes with the first tab.
    pub(super) fn start(&self, over: Option<Div>, cx: &Context<Self>) -> impl IntoElement + use<> {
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
        let hint = v_flex()
            .flex_1()
            .p_4()
            .gap_2()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child(div().max_w_full().text_center().child(strings::START_HINT))
            .child(
                self.shells_menu(
                    Button::new("first-shell")
                        .small()
                        .label(strings::LOCAL_SHELL)
                        .dropdown_caret(true),
                    Anchor::TopLeft,
                    cx,
                ),
            );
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
                    .children(over)
                    .child(v_flex().px_2().gap_2().children(self.problems(cx)))
                    .child(hint),
            )
    }
}

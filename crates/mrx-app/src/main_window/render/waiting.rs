//! What calls for an agent that waits: a button over the tabs, and the mark on its tab.

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Colorize as _, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Pixels, Rems, TestSupportExt as _, black, div, px, rems};

use super::super::MainWindow;
use crate::strings;

/// As wide as a tab can be.
pub const TAB_WIDTH: Pixels = px(220.);
/// That of the kit.
pub const TAB_HEIGHT: Rems = rems(2.);

impl MainWindow {
    /// The same number as on the taskbar button. A click does what "Next waiting agent" does.
    pub(super) fn waiting_button(&self, cx: &Context<Self>) -> Option<Button> {
        let agents = self.stage.agents()?.read(cx);
        let waiting = agents.waiting();
        if waiting.is_empty() {
            return None;
        }
        let who = strings::who_waits(&agents.places(&waiting, cx));
        // Both themes have a bright yellow, and only black can be read on it.
        let warning = cx.theme().warning;
        let colors = ButtonCustomVariant::new(cx)
            .foreground(black())
            .hover(warning.lighten(0.15))
            .active(warning.darken(0.15));
        let button = Button::new("waiting-agents")
            .custom(colors)
            // The kit makes it pale otherwise.
            .bg(warning)
            .xsmall()
            .icon(IconName::Bell)
            .label(waiting.len().to_string())
            .tooltip(who.clone())
            .accessibility_label(who)
            .on_click(cx.listener(|main, _, window, cx| {
                main.go_to_waiting(None, window, cx);
            }));
        Some(button)
    }
}

/// Lies under the texts of the tab, which cuts off what is too wide.
pub fn waits_mark(tab: u64, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    // The yellow itself cannot be seen on a light tab.
    let line = match theme.is_dark() {
        true => theme.warning,
        false => theme.warning.darken(0.35),
    };
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(TAB_WIDTH)
        .h_full()
        .bg(theme.warning.opacity(0.2))
        .child(
            div()
                .id(("tab-waits", tab))
                .test_support()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(px(3.))
                .bg(line),
        )
}

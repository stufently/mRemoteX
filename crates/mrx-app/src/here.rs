//! The mark of what is on the screen. It is the same on the tab and on its row in the tree: you are
//! here. It is neither a selection nor does it move one.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Hsla, Pixels, TestSupportExt as _, div, px};

const THICK: Pixels = px(3.);

/// The same blue in both themes.
fn line(cx: &App) -> Div {
    div().absolute().top_0().left_0().bg(cx.theme().drag_border)
}

/// Of the name next to the mark.
pub fn name_color(cx: &App) -> Hsla {
    cx.theme().tab_active_foreground
}

/// Lies at the upper edge of a tab, which cuts off what is too wide. The lower one is for an agent
/// that waits.
pub fn on_tab(width: Pixels, cx: &App) -> impl IntoElement + use<> {
    let line = line(cx).w(width).h(THICK);
    line.id("here-tab").test_support()
}

/// Lies at the left edge of a row.
pub fn on_row(cx: &App) -> impl IntoElement + use<> {
    let line = line(cx).h_full().w(THICK);
    line.id("here-row").test_support()
}

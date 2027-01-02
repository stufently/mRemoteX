//! The mark of the row in the tree with what is on the screen: you are here. It is neither a
//! selection nor does it move one.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Hsla, Pixels, TestSupportExt as _, div, px};

const THICK: Pixels = px(3.);

/// Of the name next to the mark.
pub fn name_color(cx: &App) -> Hsla {
    cx.theme().tab_active_foreground
}

/// Lies at the left edge of a row.
pub fn on_row(cx: &App) -> impl IntoElement + use<> {
    // The same blue in both themes.
    let line = div().absolute().top_0().left_0().bg(cx.theme().drag_border);
    let line = line.h_full().w(THICK);
    line.id("here-row").test_support()
}

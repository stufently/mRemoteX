//! What has become of a pasted picture, in the line over its terminal.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, TestSupportExt as _};

use super::super::MainWindow;
use crate::picture::Said;
use crate::session_tab::SessionTab;
use crate::{readable, strings};

/// None: there is nothing to say.
pub(super) fn picture_line(tab: &SessionTab, cx: &Context<MainWindow>) -> Option<Div> {
    let (id, text) = (tab.id, tab.picture.text()?);
    let said = tab.picture.said.as_ref()?;
    let color = match said {
        Said::Sending => cx.theme().info,
        Said::Failed(_) => cx.theme().danger,
        Said::Waits(_) => cx.theme().warning,
    };
    let insert = matches!(said, Said::Waits(_)).then(|| {
        Button::new("insert-picture")
            .xsmall()
            .flex_shrink_0()
            .label(strings::INSERT_PATH)
            .on_click(cx.listener(move |main, _, window, cx| main.insert_picture(id, window, cx)))
    });
    let close = (!matches!(said, Said::Sending)).then(|| {
        Button::new("forget-picture")
            .xsmall()
            .flex_shrink_0()
            .label(strings::CLOSE)
            .on_click(cx.listener(move |main, _, window, cx| main.forget_picture(id, window, cx)))
    });
    let line = readable::spoken_line("picture-state", tab.picture.turn, text);
    Some(
        h_flex()
            .gap_2()
            .min_w_0()
            .child(line.text_color(color).test_support())
            .children(insert)
            .children(close),
    )
}

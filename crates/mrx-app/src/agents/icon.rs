//! The icon of a status. Each has another shape: a color alone does not tell everybody.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, ElementId, TestSupportExt as _, div, px};
use mrx_agent::Status;

use super::Mark;
use crate::readable;

/// How pale a guess is.
const GUESS: f32 = 0.5;

pub fn icon<I: Into<ElementId>>(id: I, mark: &Mark, cx: &App) -> impl IntoElement + use<I> {
    let theme = cx.theme();
    let (icon, color) = match mark.status {
        Status::NeedsInput(_) => (IconName::Bell, theme.warning),
        Status::Error => (IconName::TriangleAlert, theme.danger),
        Status::Working => (IconName::LoaderCircle, theme.info),
        Status::Done => (IconName::CircleCheck, theme.success),
        Status::Idle => (IconName::Pause, theme.muted_foreground),
        Status::Unknown => (IconName::Bot, theme.muted_foreground),
    };
    let color = match mark.guess {
        true => color.opacity(GUESS),
        false => color,
    };
    let hint = mark.hint.clone();
    div()
        .id(id)
        .test_support()
        .flex_shrink_0()
        .child(Icon::new(icon).small().text_color(color))
        .tooltip(move |window, cx| {
            let hint = hint.clone();
            Tooltip::element(move |_, _| readable::text("agent-hint", hint.clone()).test_support())
                .max_w(px(480.))
                .build(window, cx)
        })
}

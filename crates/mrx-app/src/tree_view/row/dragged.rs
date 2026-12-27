//! A row that the user drags.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Window, div};
use mrx_core::NodeId;

/// The row that the user drags, and what is at the pointer meanwhile.
pub struct Dragged {
    pub id: NodeId,
    pub name: SharedString,
}

pub struct DragLabel(pub SharedString);

impl Render for DragLabel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded(cx.theme().radius)
            .bg(cx.theme().accent)
            .text_color(cx.theme().accent_foreground)
            .text_sm()
            .child(self.0.clone())
    }
}

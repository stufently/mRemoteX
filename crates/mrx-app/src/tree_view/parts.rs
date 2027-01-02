//! What the rows of the tree have in common.

use gpui_kit::component::tree::TreeEntry;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, FontWeight, SharedString, TestSupportExt as _, div, px};
use mrx_core::NodeId;

use super::TreeView;
use crate::here;

/// How far each level is moved to the right.
pub const STEP: f32 = 14.;

/// At the end of a row.
pub fn caption(text: SharedString) -> impl IntoElement {
    div()
        .id("caption")
        .test_support()
        .flex_shrink_0()
        .max_w(px(96.))
        .truncate()
        .text_xs()
        .child(text)
}

/// Takes the room that the rest of the row leaves.
pub fn name(is_here: bool, cx: &App) -> Div {
    let name = div().flex_1().min_w_0().truncate();
    match is_here {
        true => name
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(here::name_color(cx)),
        false => name,
    }
}

impl TreeView {
    pub(super) fn chevron(
        &self,
        index: usize,
        id: NodeId,
        entry: &TreeEntry,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let icon = match entry.is_expanded() {
            true => IconName::ChevronDown,
            false => IconName::ChevronRight,
        };
        div()
            .id(("chevron", index))
            .size_4()
            .flex_shrink_0()
            .when(entry.is_folder(), |this| {
                this.child(Icon::new(icon).small())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle(id, cx);
                    }))
            })
    }
}

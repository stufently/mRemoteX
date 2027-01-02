//! An agent in a tab without tmux, under its server.

use gpui_kit::component::h_flex;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, ClickEvent, Context, MouseButton, TestSupportExt as _, div, px};
use mrx_core::NodeId;

use super::TreeView;
use super::branches::RowId;
use super::parts::{self, STEP, caption};
use super::row::Dragged;
use crate::agents::{InTab, Mark, icon::hint, icon::icon};
use crate::{here, strings};

/// What a screen reader says.
pub fn label(tab: &InTab) -> String {
    let label = strings::row_with_caption(&tab.title, &Mark::of(&tab.sign).words);
    strings::row_with_caption(&label, strings::IN_TAB)
}

impl TreeView {
    pub(super) fn tab_row(
        &self,
        index: usize,
        depth: usize,
        (server, id): (NodeId, u64),
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(tab) = self.tab(server, id) else {
            return div().into_any_element();
        };
        let row = RowId::Tab(server, id);
        let is_here = self.here == Some(row);
        let agent = strings::agent_name(tab.sign.shown.agent);
        // A narrow tree cuts the title.
        let mut mark = Mark::of(&tab.sign);
        mark.hint = format!("{}\n{}", tab.title, mark.hint).into();
        h_flex()
            .id(("tab-row", index))
            .w_full()
            .h(px(26.))
            .gap_1()
            .pl(px(4. + STEP * depth as f32))
            // The scrollbar lies over the rows.
            .pr(Scrollbar::width())
            .text_sm()
            .children(is_here.then(|| here::on_row(cx)))
            .child(div().size_4().flex_shrink_0())
            .child(icon(("agent-status", index), &mark, cx))
            .child(
                parts::name(is_here, cx)
                    .id(("tab-title", index))
                    .test_support()
                    .child(tab.title.clone())
                    .tooltip(hint(&mark)),
            )
            .child(caption(agent.into()))
            .child(caption(strings::IN_TAB.into()))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.on_row_click(row, event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.select(row, cx)),
            )
            // Otherwise it would go to the room under the rows.
            .on_drop(cx.listener(|this, _: &Dragged, _, cx| {
                this.drop = None;
                cx.notify();
            }))
            .into_any_element()
    }
}

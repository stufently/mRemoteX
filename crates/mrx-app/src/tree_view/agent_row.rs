//! An agent under its session, if the session has several.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::h_flex;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::tree::TreeEntry;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, ClickEvent, Context, MouseButton, TestSupportExt as _, div, px};
use mrx_core::NodeId;
use mrx_tmux::SessionKey;

use super::TreeView;
use super::branches::RowId;
use super::parts::STEP;
use super::row::Dragged;
use crate::agents::{InPane, Mark, icon::hint, icon::icon};
use crate::strings;
use crate::visible::visible_text;

/// What a screen reader says.
pub fn label(agent: &InPane) -> String {
    at_its_place(&Mark::of(&agent.sign).words, agent)
}

fn at_its_place(text: &str, agent: &InPane) -> String {
    let place = &agent.place;
    // Any program in the window can give it a name.
    strings::agent_in_pane(text, place.window, &visible_text(&place.name), place.pane)
}

impl TreeView {
    pub(super) fn agent_row(
        &self,
        index: usize,
        (server, key, pane): (NodeId, SessionKey, u32),
        entry: &TreeEntry,
        cx: &Context<Self>,
    ) -> AnyElement {
        let session = self.session(server, &key);
        let agent = session.and_then(|session| {
            let mut agents = session.agents.iter();
            agents.find(|agent| agent.pane == pane)
        });
        let Some(agent) = agent else {
            return div().into_any_element();
        };
        let row = RowId::Agent(server, key, pane);
        let name = strings::agent_name(agent.sign.shown.agent);
        let place = at_its_place(name, agent);
        // A narrow tree cuts the end off, and there is the pane.
        let mut mark = Mark::of(&agent.sign);
        mark.hint = format!("{place}\n{}", mark.hint).into();
        h_flex()
            .id(("agent", index))
            .w_full()
            .h(px(26.))
            .gap_1()
            .pl(px(4. + STEP * entry.depth() as f32))
            // The scrollbar lies over the rows.
            .pr(Scrollbar::width())
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(div().size_4().flex_shrink_0())
            .child(icon(("agent-status", index), &mark, cx))
            .child(
                div()
                    .id(("agent-place", index))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(place)
                    .tooltip(hint(&mark)),
            )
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

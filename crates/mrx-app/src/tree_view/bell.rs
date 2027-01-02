//! The icon of the agents that are under a folded row.

use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, div};
use mrx_core::NodeId;

use super::{TreeRequest, TreeView};
use crate::agents::{Mark, icon::icon};

impl TreeView {
    /// `leads`: somebody waits there, and a click goes to them.
    pub(super) fn bell(
        &self,
        index: usize,
        id: NodeId,
        mark: &Mark,
        leads: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(("agent-bell", index))
            .flex_shrink_0()
            .when(leads, |this| {
                this.cursor_pointer()
                    .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        // The second click of a double click would lead to the next one.
                        if event.click_count() == 1 {
                            cx.emit(TreeRequest::OpenWaiting(id));
                        }
                    }))
            })
            .child(icon(("agent-status", index), mark, cx))
    }
}

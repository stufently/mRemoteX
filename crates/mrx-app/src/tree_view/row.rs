//! One row of the tree.

mod dragged;

use gpui_kit::component::input::{Escape, Input};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::tree::TreeEntry;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, DragMoveEvent, MouseButton, SharedString, TestSupportExt as _,
    Window, div, px,
};
use mrx_core::NodeId;

use super::TreeView;
use super::branches::RowId;
use super::drag::{Drop, drop_target};
use crate::strings;
use dragged::DragLabel;
pub use dragged::Dragged;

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

impl TreeView {
    pub(super) fn row(&self, index: usize, entry: &TreeEntry, cx: &Context<Self>) -> AnyElement {
        let found = match self.nodes.get(&entry.item().id).copied() {
            Some(RowId::Session(server, key)) => {
                return self.session_row(index, (server, key), entry, cx);
            }
            Some(RowId::Node(id)) => {
                let look = self.look(id, entry.is_expanded(), cx);
                look.map(|look| (id, look))
            }
            None => None,
        };
        let Some((id, look)) = found else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let name = look.name;
        let line = |at_top: bool| {
            let line = div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(2.))
                .bg(theme.drag_border);
            if at_top {
                line.top_0()
            } else {
                line.bottom_0()
            }
        };
        let drop = self.drop.filter(|drop| drop.row() == id);
        let content = h_flex()
            .id(("node", index))
            .relative()
            .w_full()
            .h(px(26.))
            .gap_1()
            .pl(px(4. + STEP * entry.depth() as f32))
            // The scrollbar lies over the rows.
            .pr(Scrollbar::width())
            .text_sm()
            .child(self.chevron(index, id, entry, cx))
            .child(
                Icon::new(look.icon)
                    .small()
                    .text_color(theme.muted_foreground),
            )
            .when_some(look.color, |row, color| row.text_color(color));
        let content = match self.renaming.as_ref().filter(|renaming| renaming.id == id) {
            Some(renaming) => content.child(
                div()
                    .flex_1()
                    .on_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.end_rename(false, window, cx);
                    }))
                    .child(
                        Input::new(&renaming.name)
                            .id("rename")
                            .xsmall()
                            .aria_label(strings::RENAME),
                    ),
            ),
            None => content
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .on_drag(Dragged { id, name }, |dragged, _, _, cx| {
                    cx.new(|_| DragLabel(dragged.name.clone()))
                }),
        };
        content
            // The name of the row for a screen reader has it already.
            .children(look.caption.map(caption))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                // The list would open a folder at the first click.
                cx.stop_propagation();
                this.on_row_click(RowId::Node(id), event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.select(RowId::Node(id), cx)),
            )
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<Dragged>, _, cx| {
                    let (bounds, pointer) = (event.bounds, event.event.position);
                    let target = bounds.contains(&pointer).then(|| {
                        drop_target(
                            id,
                            look.kind,
                            (pointer.y - bounds.top()) / bounds.size.height,
                        )
                    });
                    let moved = event.drag(cx).id;
                    this.point_at(id, moved, target, cx);
                }),
            )
            .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                let to = this.drop.filter(|drop| drop.row() == id);
                if to.is_some() {
                    this.drop_on(dragged.id, to, window, cx);
                }
            }))
            .when(drop == Some(Drop::Into(id)), |row| {
                row.bg(theme.drop_target)
            })
            .when(drop == Some(Drop::Before(id)), |row| row.child(line(true)))
            .when(drop == Some(Drop::After(id)), |row| row.child(line(false)))
            .into_any_element()
    }

    fn chevron(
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

    pub(super) fn on_row_click(
        &mut self,
        row: RowId,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| RowId::Node(renaming.id) == row)
        {
            return;
        }
        self.select(row, cx);
        self.focus(window, cx);
        // Not with a third click.
        if event.click_count() == 2 {
            self.open(row, cx);
        }
    }
}

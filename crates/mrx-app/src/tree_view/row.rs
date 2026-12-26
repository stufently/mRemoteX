//! One row of the tree.

use gpui_kit::component::input::{Escape, Input};
use gpui_kit::component::tree::TreeEntry;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, DragMoveEvent, MouseButton, SharedString, Window, div, px,
};
use mrx_core::NodeId;

use super::TreeView;
use super::drag::{Drop, RowKind, drop_target, place};
use crate::strings;

/// How far each level is moved to the right.
const STEP: f32 = 14.;

/// The row that the user drags, and what is at the pointer meanwhile.
pub struct Dragged {
    pub id: NodeId,
    name: SharedString,
}

struct DragLabel(SharedString);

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

impl TreeView {
    pub(super) fn row(&self, index: usize, entry: &TreeEntry, cx: &Context<Self>) -> AnyElement {
        let Some(&id) = self.nodes.get(&entry.item().id) else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let is_folder = entry.is_folder();
        let name = entry.item().label.clone();
        let kind = if is_folder {
            RowKind::Folder
        } else {
            RowKind::Server
        };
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
            .pr_2()
            .text_sm()
            .child(self.chevron(index, id, entry, cx))
            .child(
                Icon::new(match (is_folder, entry.is_expanded()) {
                    (true, true) => IconName::FolderOpen,
                    (true, false) => IconName::Folder,
                    (false, _) => IconName::SquareTerminal,
                })
                .small()
                .text_color(theme.muted_foreground),
            );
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
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                // The list would open a folder at the first click.
                cx.stop_propagation();
                this.on_row_click(id, event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| this.select(id, cx)),
            )
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<Dragged>, _, cx| {
                    let (bounds, pointer) = (event.bounds, event.event.position);
                    let target = bounds.contains(&pointer).then(|| {
                        drop_target(id, kind, (pointer.y - bounds.top()) / bounds.size.height)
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

    fn on_row_click(
        &mut self,
        id: NodeId,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| renaming.id == id)
        {
            return;
        }
        self.select(id, cx);
        self.focus(window, cx);
        // Not with a third click.
        if event.click_count() == 2 {
            self.open(id, cx);
        }
    }

    /// Every row hears of every move of the pointer. Only a place that takes the moved node is
    /// marked, and a place that does not also ends the mark of another row.
    fn point_at(
        &mut self,
        row: NodeId,
        moved: NodeId,
        target: Option<Drop>,
        cx: &mut Context<Self>,
    ) {
        let is_here = self.drop.is_some_and(|drop| drop.row() == row);
        if target.is_none() && !is_here {
            return;
        }
        let tree = &self.workspace.read(cx).document.tree;
        let taken = target.filter(|_| place(tree, moved, target).is_some());
        if self.drop != taken {
            self.drop = taken;
            cx.notify();
        }
    }
}

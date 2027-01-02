//! How the tree looks.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::tree::tree;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div};
use mrx_core::NodeKind;

use super::branches::RowId;
use super::row::Dragged;
use super::{KEY_CONTEXT, TreeRequest, TreeView, main_menu, menu};
use crate::strings;

impl Render for TreeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = match (self.nodes.is_empty(), &self.found) {
            (false, _) => None,
            (true, Some(_)) => Some(strings::NOTHING_FOUND),
            (true, None) => Some(strings::NO_SERVERS),
        };
        v_flex()
            .size_full()
            .child(self.toolbar(cx))
            .child(
                div()
                    .px_2()
                    .pb_2()
                    .on_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.end_search(window, cx);
                        this.focus(window, cx);
                    }))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.search)
                                        .id("tree-search")
                                        .small()
                                        .aria_label(strings::SEARCH)
                                        .prefix(Icon::new(IconName::Search).small()),
                                ),
                            )
                            .child(self.new_session(cx)),
                    ),
            )
            .children(hint.map(|hint| {
                div()
                    .px_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(gpui_kit::component::label::Label::new(hint).id("tree-hint"))
            }))
            .child(self.rows(cx))
    }
}

impl TreeView {
    /// For the selected server. The row above has no room for it.
    fn new_session(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let server = self.selected.map(RowId::node).filter(|id| {
            let tree = &self.workspace.read(cx).document.tree;
            let node = tree.get(*id);
            node.is_some_and(|node| matches!(node.kind, NodeKind::Server { .. }))
        });
        Button::new("tree-new-session")
            .small()
            .icon(IconName::Plus)
            .tooltip(strings::NEW_SESSION)
            .accessibility_label(strings::NEW_SESSION)
            .disabled(server.is_none())
            .on_click(cx.listener(move |_, _, _, cx| {
                if let Some(server) = server {
                    cx.emit(TreeRequest::NewSession(server));
                }
            }))
    }

    fn toolbar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        h_flex()
            // The narrowest side has no room for all of them in one line.
            .flex_wrap()
            .p_2()
            .gap_1()
            .child(
                Button::new("tree-menu")
                    .ghost()
                    .small()
                    .icon(IconName::Menu)
                    .tooltip(strings::MENU)
                    .accessibility_label(strings::MENU)
                    .dropdown_menu(move |menu, _, cx| main_menu::of_tree(menu, &view, cx)),
            )
            .child(
                Button::new("add-server")
                    .small()
                    .label(strings::ADD_SERVER)
                    .on_click(cx.listener(|this, _, window, cx| this.ask_for_server(window, cx))),
            )
            .child(
                Button::new("add-folder")
                    .small()
                    .label(strings::ADD_FOLDER)
                    .on_click(cx.listener(|this, _, window, cx| this.add_folder(window, cx))),
            )
            .child(
                Button::new("hide-side")
                    .ml_auto()
                    .ghost()
                    .small()
                    .icon(IconName::PanelLeftClose)
                    .tooltip(strings::HIDE_SIDE_HINT)
                    .accessibility_label(strings::HIDE_SIDE_HINT)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(TreeRequest::HideSide))),
            )
    }

    fn rows(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (view, of_menu) = (cx.weak_entity(), cx.weak_entity());
        div()
            .id("servers")
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_open))
            .on_action(cx.listener(Self::on_rename))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_find))
            .flex_1()
            .min_h_0()
            // A row takes what falls on it, so this is the room under the rows.
            .on_drop(cx.listener(|this, dragged: &Dragged, window, cx| {
                this.drop_on(dragged.id, None, window, cx);
            }))
            .child(
                tree(&self.list, move |index, entry, _, _, cx| {
                    let row = ListItem::new(("row", index)).p_0();
                    let view = view.clone();
                    match view.upgrade() {
                        Some(this) => {
                            row.child(this.update(cx, |this, cx| this.row(index, entry, cx)))
                        }
                        None => row,
                    }
                })
                .context_menu(move |_, entry, popup, _, cx| {
                    menu::of_row(popup, &entry.item().id, &of_menu, cx)
                }),
            )
    }
}

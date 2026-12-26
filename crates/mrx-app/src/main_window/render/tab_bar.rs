//! The tabs, the menu of a tab and the menu "+".

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, div, px};

use super::super::MainWindow;
use super::session::{dot, state_color};
use crate::local_shells::{self, Choose};
use crate::strings;

impl MainWindow {
    /// The button opens a menu with the shells of this computer.
    pub(super) fn shells_menu(
        &self,
        button: Button,
        anchor: Anchor,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (main, shells) = (cx.weak_entity(), self.shells.clone());
        let choose: Rc<Choose> = Rc::new(move |id, window, cx| {
            let _ = main.update(cx, |main, cx| main.open_shell(id, window, cx));
        });
        let button = button.tooltip(strings::NEW_SHELL);
        button.dropdown_menu_with_anchor(anchor, move |menu, window, cx| {
            local_shells::fill(menu, &shells, choose.clone(), window, cx)
        })
    }

    pub(super) fn tab_bar(&self, active: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let menus: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| (tab.id, tab.changed_key.is_some()))
            .collect();
        let main = cx.weak_entity();
        let moved = main.clone();
        let tabs = self.tabs.iter().enumerate().map(|(index, tab)| {
            Tab::new()
                .label(tab.title.clone())
                .prefix(div().pl_2().child(dot(state_color(tab, cx))))
                .suffix(
                    div().pr_1().child(
                        Button::new(("close-tab", tab.id))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip(strings::CLOSE_TAB)
                            .on_click(cx.listener(move |main, _, window, cx| {
                                cx.stop_propagation();
                                main.close_tab(index, window, cx);
                            })),
                    ),
                )
        });
        TabBar::new("tabs")
            .selected_index(active)
            .max_width(px(220.))
            .menu(true)
            .track_scroll(&self.tab_scroll)
            .suffix(
                div().px_1().child(
                    self.shells_menu(
                        Button::new("new-shell")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus),
                        Anchor::TopRight,
                        cx,
                    ),
                ),
            )
            .children(tabs)
            .on_click(cx.listener(|main, index: &usize, window, cx| {
                main.select_tab(*index, window, cx);
            }))
            .on_reorder(move |from, to, window, cx| {
                let _ = moved.update(cx, |main, cx| main.move_tab(from, to, window, cx));
            })
            .context_menu(move |index, menu, _, _| {
                let Some((tab, key_has_changed)) = menus.get(index).copied() else {
                    return menu;
                };
                let main = main.clone();
                menu.item(
                    PopupMenuItem::new(strings::REPLACE_KEY_COMMAND)
                        .disabled(!key_has_changed)
                        .on_click(move |_, window, cx| {
                            let _ = main.update(cx, |main, cx| {
                                main.ask_to_replace(tab, window, cx);
                            });
                        }),
                )
            })
    }
}

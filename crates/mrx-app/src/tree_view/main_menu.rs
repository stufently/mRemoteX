//! The menu above the tree.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, Context, WeakEntity, Window};
use mrx_core::OriginSource;

use super::menu::{Act, item};
use super::{TreeRequest, TreeView};
use crate::main_window::{FindInTerminal, FullScreen, NextAgent, QuickConnection, ToggleSide};
use crate::{import, settings, strings};

/// Of the button above the tree.
pub fn of_tree(menu: PopupMenu, view: &WeakEntity<TreeView>, cx: &App) -> PopupMenu {
    let selected = view
        .upgrade()
        .and_then(|view| view.read(cx).selected?.only_node());
    let of_selected = |label, act: Act| {
        let act = move |view: &mut TreeView, window: &mut Window, cx: &mut Context<TreeView>| {
            if let Some(id) = selected {
                act(view, id, window, cx);
            }
        };
        item(label, view, act).disabled(selected.is_none())
    };
    let import_item = |label, source| {
        item(label, view, move |view, window, cx| {
            import::open(source, view.workspace.clone(), window, cx);
        })
    };
    let properties = match settings::current(cx).properties_hidden {
        true => item(strings::SHOW_PROPERTIES, view, |_, _, cx| {
            cx.emit(TreeRequest::ShowProperties);
        }),
        false => item(strings::HIDE_PROPERTIES, view, |_, _, cx| {
            cx.emit(TreeRequest::HideProperties);
        }),
    };
    menu.item(item(strings::NEW_SERVER, view, TreeView::ask_for_server))
        .item(item(strings::NEW_FOLDER, view, TreeView::add_folder))
        .separator()
        .item(of_selected(strings::RENAME, TreeView::rename))
        .item(of_selected(strings::DUPLICATE, TreeView::duplicate))
        .item(of_selected(strings::DELETE, TreeView::ask_to_delete))
        .separator()
        .item(import_item(
            strings::IMPORT_FROM_MREMOTENG,
            OriginSource::MremoteNg,
        ))
        .item(import_item(
            strings::IMPORT_FROM_SSH_CONFIG,
            OriginSource::SshConfig,
        ))
        .separator()
        .item(PopupMenuItem::new(strings::NEXT_AGENT).action(Box::new(NextAgent)))
        .item(PopupMenuItem::new(strings::FIND_IN_TERMINAL).action(Box::new(FindInTerminal)))
        .item(PopupMenuItem::new(strings::QUICK_CONNECT).action(Box::new(QuickConnection)))
        .item(item(strings::SEARCH, view, |view, window, cx| {
            view.find(window, cx);
        }))
        .separator()
        .item(PopupMenuItem::new(strings::HIDE_SIDE).action(Box::new(ToggleSide)))
        .item(properties)
        .item(
            PopupMenuItem::new(strings::FULL_SCREEN)
                .action(Box::new(FullScreen))
                .on_click(|_, window, _| window.toggle_fullscreen()),
        )
}

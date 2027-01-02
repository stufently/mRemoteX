//! The menu of a row.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, Context, Entity, SharedString, WeakEntity, Window};
use mrx_core::{NodeId, NodeKind, Secret, Source};

use super::branches::RowId;
use super::{TreeRequest, TreeView, clipboard_menu, session_row};
use crate::clipboard::{self, Attempt};
use crate::password_clipboard::CopyError;
use crate::question::{self, Question};
use crate::settings;
use crate::strings;
use crate::visible::visible_text;
use crate::workspace::Workspace;

pub(super) type Act = fn(&mut TreeView, NodeId, &mut Window, &mut Context<TreeView>);

pub fn item(
    label: &'static str,
    view: &WeakEntity<TreeView>,
    act: impl Fn(&mut TreeView, &mut Window, &mut Context<TreeView>) + 'static,
) -> PopupMenuItem {
    let view = view.clone();
    PopupMenuItem::new(label).on_click(move |_, window, cx| {
        let _ = view.update(cx, |view, cx| act(view, window, cx));
    })
}

/// For the row under the pointer, or the selected one after Shift+F10.
pub fn of_row(
    menu: PopupMenu,
    key: &SharedString,
    view: &WeakEntity<TreeView>,
    cx: &App,
) -> PopupMenu {
    let Some(tree) = view.upgrade() else {
        return menu;
    };
    let tree = tree.read(cx);
    let id = match tree.nodes.get(key) {
        Some(&RowId::Node(id)) => id,
        Some(&row @ (RowId::Session(server, key) | RowId::Agent(server, key, _))) => {
            return session_row::menu(menu, row, (server, key), view, tree, cx);
        }
        Some(&row @ RowId::Tab(..)) => {
            return menu.item(item(strings::OPEN, view, move |view, _, cx| {
                view.open(row, cx);
            }));
        }
        None => return menu,
    };
    let workspace = tree.workspace.read(cx);
    let Some(node) = workspace.document.tree.get(id) else {
        return menu;
    };
    let is_server = matches!(node.kind, NodeKind::Server { .. });
    let of_node = |label, act: Act| {
        item(label, view, move |view, window, cx| {
            act(view, id, window, cx)
        })
    };
    let mut menu = menu;
    if is_server {
        menu = menu.item(of_node(strings::OPEN, |view, id, _, cx| {
            view.open(RowId::Node(id), cx);
        }));
        menu = session_row::menu_of_server(menu, id, view, tree, cx).separator();
    }
    menu = menu
        .item(of_node(strings::RENAME, TreeView::rename))
        .item(of_node(strings::DUPLICATE, TreeView::duplicate));
    if has_saved_password(workspace, id) {
        menu = menu.item(of_node(strings::COPY_PASSWORD, |view, id, window, cx| {
            ask_to_copy(&view.workspace, id, window, cx);
        }));
    }
    if is_server {
        menu = menu.item(of_node(strings::REPLACE_KEY_COMMAND, |_, id, _, cx| {
            cx.emit(TreeRequest::ReplaceKey(id));
        }));
        menu = clipboard_menu::add_answer(menu, id, view, workspace);
    }
    // Otherwise they are right under the tree.
    if settings::current(cx).properties_hidden {
        menu = menu.item(of_node(strings::PROPERTIES, |view, id, _, cx| {
            view.select(RowId::Node(id), cx);
            cx.emit(TreeRequest::ShowProperties);
        }));
    }
    menu.separator()
        .item(of_node(strings::DELETE, TreeView::ask_to_delete))
}

/// Its own one or that of a folder.
pub fn has_saved_password(workspace: &Workspace, id: NodeId) -> bool {
    let document = &workspace.document;
    let settings = document.tree.resolve(id);
    settings.is_some_and(|settings| match settings.password.value {
        Secret::Saved(id) => document.secrets.get(id).is_some(),
        Secret::Ask => false,
    })
}

pub fn ask_to_copy(workspace: &Entity<Workspace>, id: NodeId, window: &mut Window, cx: &mut App) {
    let tree = &workspace.read(cx).document.tree;
    let (Some(node), Some(settings)) = (tree.get(id), tree.resolve(id)) else {
        return;
    };
    let mut text = vec![SharedString::from(strings::COPY_TEXT)];
    if let Source::Folder(folder) = settings.password.from
        && let Some(folder) = tree.get(folder)
    {
        text.push(strings::password_comes_from(&visible_text(&folder.name)).into());
    }
    let question = Question {
        title: strings::copy_question(&visible_text(&node.name)).into(),
        text,
        names: Vec::new(),
        agree: ("copy-agree", strings::COPY),
    };
    let (workspace, asked) = (workspace.clone(), settings.password.value);
    question::ask(question, window, cx, move |yes, window, cx| {
        if yes {
            copy(workspace, id, asked, window, cx);
        }
    });
}

/// `asked`: the password that the question was about.
fn copy(
    workspace: Entity<Workspace>,
    id: NodeId,
    asked: Secret,
    window: &mut Window,
    cx: &mut App,
) {
    let attempts = move |_: &Window, cx: &mut App| -> Box<dyn FnMut(&mut App) -> Attempt> {
        let state = workspace.read(cx).clipboard_state();
        Box::new(move |cx| {
            workspace.update(cx, |workspace, cx| {
                let settings = workspace.document.tree.resolve(id);
                let is_same = settings.is_some_and(|settings| settings.password.value == asked);
                if !is_same {
                    return Attempt::Changed;
                }
                match workspace.copy_password(id, state, cx) {
                    Ok(()) => Attempt::Done,
                    Err(CopyError::Busy) => Attempt::Busy,
                    Err(CopyError::NothingSaved | CopyError::Changed | CopyError::Failed) => {
                        Attempt::Changed
                    }
                }
            })
        })
    };
    clipboard::keep_trying(
        attempts,
        strings::PASSWORD_NOT_COPIED,
        window,
        cx,
        |_, _| {},
    );
}

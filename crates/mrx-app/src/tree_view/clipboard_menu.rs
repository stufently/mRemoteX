//! Whether a server may write to the clipboard, in its menu.

use gpui_kit::WeakEntity;
use gpui_kit::component::menu::PopupMenu;
use mrx_core::NodeId;

use super::TreeView;
use super::menu::item;
use crate::login_target::Target;
use crate::strings;
use crate::workspace::Workspace;

/// Nothing without an answer for the login that the server has now.
pub fn add_answer(
    menu: PopupMenu,
    server: NodeId,
    view: &WeakEntity<TreeView>,
    workspace: &Workspace,
) -> PopupMenu {
    let account = Target::of(&workspace.document, server).map(|target| target.account());
    let answer = account.and_then(|account| Some((workspace.clipboard_answer(&account)?, account)));
    let Some((allow, account)) = answer else {
        return menu;
    };
    let state = item(strings::clipboard_answer(allow), view, |_, _, _| {}).disabled(true);
    let again = item(strings::ASK_AGAIN, view, move |view, _, cx| {
        view.workspace.update(cx, |workspace, cx| {
            workspace.ask_about_clipboard(&account, cx);
        });
    });
    menu.separator().item(state).item(again)
}

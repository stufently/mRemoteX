//! The sessions of tmux under a server. They are not in the document, so nothing here renames,
//! moves or deletes them.

use gpui_kit::assets::IconName as Pictures;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::tree::TreeEntry;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, MouseButton, TestSupportExt as _, WeakEntity, div, px,
};
use mrx_core::NodeId;
use mrx_tmux::SessionKey;
use mrx_tmux::watch::Rows;

use super::branches::RowId;
use super::menu::item;
use super::parts::{STEP, caption};
use super::row::Dragged;
use super::{TreeRequest, TreeView};
use crate::agents::{Mark, icon::icon};
use crate::tmux::{State, known_sessions};
use crate::{readable, strings};

impl TreeView {
    pub(super) fn session_row(
        &self,
        index: usize,
        (server, key): (NodeId, SessionKey),
        entry: &TreeEntry,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(session) = self.session(server, &key) else {
            return div().into_any_element();
        };
        let (grey, row) = (cx.theme().muted_foreground, RowId::Session(server, key));
        h_flex()
            .id(("session", index))
            .w_full()
            .h(px(26.))
            .gap_1()
            .pl(px(4. + STEP * entry.depth() as f32))
            // The scrollbar lies over the rows.
            .pr(Scrollbar::width())
            .text_sm()
            .when(session.old.is_some(), |this| this.text_color(grey))
            .child(
                // Always there, so a pin moves nothing and takes no room from the name.
                div()
                    .size_4()
                    .flex_shrink_0()
                    .children(session.is_pinned.then(|| {
                        let pin = Icon::new(Pictures::Pin).small().text_color(grey);
                        div().id("pinned").test_support().child(pin)
                    })),
            )
            .child(match Mark::of_session(&session.agents) {
                Some(mark) => icon(("agent-status", index), &mark, cx).into_any_element(),
                None => Icon::new(IconName::Frame)
                    .small()
                    .text_color(grey)
                    .into_any_element(),
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(session.name.clone()),
            )
            .children(session.only_agent().map(|name| caption(name.into())))
            .child(match session.old {
                Some(why) => caption(why.into()).into_any_element(),
                None => state_icon(index, session.state, cx).into_any_element(),
            })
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

/// Who shows the session. Without anybody the place stays empty, so that nothing moves.
fn state_icon(index: usize, state: Option<State>, cx: &App) -> impl IntoElement + use<> {
    let (icon, hint) = match state {
        Some(State::Open) => (Pictures::AppWindow, strings::SESSION_OPEN_HINT),
        Some(State::InUse) => (Pictures::User, strings::SESSION_IN_USE_HINT),
        None => return div().size_4().flex_shrink_0().into_any_element(),
    };
    let icon = Icon::new(icon).small();
    div()
        .id(("session-state", index))
        .test_support()
        .size_4()
        .flex_shrink_0()
        .child(icon.text_color(cx.theme().muted_foreground))
        .tooltip(readable::whole_text(hint.into()))
        .into_any_element()
}

pub fn menu(
    menu: PopupMenu,
    row: RowId,
    (server, key): (NodeId, SessionKey),
    view: &WeakEntity<TreeView>,
    tree: &TreeView,
    cx: &App,
) -> PopupMenu {
    // Without an answer of the server nobody knows what would end.
    let is_live = matches!(tree.sessions.read(cx).rows(server), Rows::Live(_));
    let open = item(strings::OPEN, view, move |view, _, cx| view.open(row, cx));
    let end = item(strings::END_SESSION, view, move |_, _, cx| {
        cx.emit(TreeRequest::EndSession(server, key));
    });
    let mut sessions = known_sessions(tree.sessions.read(cx).rows(server)).iter();
    let pin = sessions.find(|session| session.key == key).map(|session| {
        let name = session.name.clone();
        let is_pinned = tree
            .workspace
            .read(cx)
            .document
            .session
            .is_pinned(server, &name);
        let label = if is_pinned {
            strings::UNPIN
        } else {
            strings::PIN
        };
        item(label, view, move |view, _, cx| {
            view.workspace.update(cx, |workspace, cx| {
                workspace.set_pinned(server, name.clone(), !is_pinned, cx);
            });
        })
    });
    let menu = menu.item(open);
    let menu = match pin {
        Some(pin) => menu.item(pin),
        None => menu,
    };
    menu.separator().item(end.disabled(!is_live))
}

/// What the menu of a server says about its sessions.
pub fn menu_of_server(
    menu: PopupMenu,
    server: NodeId,
    view: &WeakEntity<TreeView>,
    tree: &TreeView,
    cx: &App,
) -> PopupMenu {
    let new = item(strings::NEW_SESSION, view, move |_, _, cx| {
        cx.emit(TreeRequest::NewSession(server));
    });
    let why = tree.sessions.read(cx).why(server);
    let why = why.map(|why| {
        let why = strings::no_sessions(why);
        item(why, view, |_, _, _| {}).disabled(true)
    });
    let menu = menu.item(new);
    let menu = match why {
        Some(why) => menu.item(why),
        None => menu,
    };
    let can_run = tree.sessions.read(cx).can_run(server);
    let status = item(strings::AGENT_STATUS, view, move |_, _, cx| {
        cx.emit(TreeRequest::AgentStatus(server));
    });
    menu.item(status.disabled(!can_run))
}

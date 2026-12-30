//! When the window for a new session comes, and what follows from its answer.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_core::NodeId;

use super::monitor::server_of;
use crate::agent_setup;
use crate::main_window::MainWindow;
use crate::new_session::{self, Place};
use crate::strings;
use crate::visible::visible_text;

impl MainWindow {
    /// From the tree, or from a tab whose session is gone.
    pub(in crate::main_window) fn new_session(
        &mut self,
        server: NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_for_session(server, None, window, cx);
    }

    /// Shows the window for the status of the agents there.
    pub(in crate::main_window) fn set_up_agents(
        &mut self,
        server: NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(workspace), Some(sessions)) = (self.stage.workspace(), self.stage.sessions())
        else {
            return;
        };
        if let Some(node) = workspace.read(cx).document.tree.get(server) {
            let name = visible_text(&node.name);
            agent_setup::open(server, &name, sessions, workspace, window, cx);
        }
    }

    /// Nothing was created: the window comes back, with what was typed. It waits until nothing
    /// else is open and its tab is on the screen, and the caller sees that nobody types in a
    /// field, or it would take the keyboard from there.
    pub(in crate::main_window) fn show_refused(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.tabs.active_tab().filter(|tab| tab.wants_window());
        if let Some(tab) = tab
            && !window.has_active_dialog(cx)
            && let Some(server) = server_of(tab)
        {
            self.ask_for_session(server, Some(tab.id), window, cx);
        }
    }

    /// `tab` has tried it already, and gets the answer.
    pub(super) fn ask_for_session(
        &mut self,
        server: NodeId,
        tab: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        // The window shows the reason all the time.
        let (Some(_), Some(workspace)) = (self.stage.keys(), self.stage.workspace()) else {
            return;
        };
        let document = &workspace.read(cx).document;
        let node = document.tree.get(server);
        let folders = document.session.folders.get(&server);
        let sessions = self.stage.sessions();
        let place = node.map(|node| Place {
            server: visible_text(&node.name),
            folders: folders.cloned().unwrap_or_default(),
            ends_unattached: sessions
                .is_some_and(|sessions| sessions.read(cx).ends_unattached(server)),
        });
        let filled = tab.and_then(|id| self.tab_of(id)?.take_filled());
        let Some(place) = place else {
            return self.server_is_gone(tab, cx);
        };
        let is_warned = place.ends_unattached;
        let main = cx.weak_entity();
        new_session::open(place, filled, window, cx, move |filled, window, cx| {
            let _ = main.update(cx, |main, cx| match filled {
                Some(filled) => {
                    main.create_session(server, tab, filled, is_warned, window, cx);
                }
                None => main.leave_refused(tab, window, cx),
            });
        });
    }

    pub(super) fn server_is_gone(&mut self, tab: Option<u64>, cx: &mut Context<Self>) {
        match tab.and_then(|id| self.tab_of(id)) {
            Some(tab) => tab.stop(strings::SERVER_IS_GONE, cx),
            None => self.problem = Some(strings::SERVER_IS_GONE.into()),
        }
        cx.notify();
    }

    /// The user does not want the session any more. A tab that may have created one stays.
    fn leave_refused(&mut self, tab: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let index = {
            let mut tabs = self.tabs.iter();
            tabs.position(|other| Some(other.id) == tab && other.is_refused())
        };
        if let Some(index) = index {
            self.close_tab(index, window, cx);
        }
    }
}

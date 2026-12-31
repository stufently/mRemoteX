//! The tabs of the last time. Those with a session of tmux connect by themselves after that, a local
//! shell starts when its tab is shown for the first time, the others only when the user wants it.

use gpui_kit::{Context, Window};
use mrx_core::{Document, SavedTab};
use mrx_ssh::HostId;

use super::MainWindow;
use super::connect::server_origin;
use super::tmux::session_origin;
use crate::session_tab::{Origin, SessionTab};
use crate::visible::visible_text;

impl MainWindow {
    /// Call it once, when the data is open.
    pub(super) fn restore_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.stage.workspace() else {
            return;
        };
        let document = &workspace.read(cx).document;
        let session = &document.session;
        let mut active = 0;
        let mut origins = Vec::new();
        for (index, saved) in session.tabs.iter().enumerate() {
            let origin = match saved {
                SavedTab::Local(id) => Some(self.shell_origin(id, cx)),
                _ => origin(document, saved),
            };
            if let Some(origin) = origin {
                origins.push(origin);
                // The active tab, or the nearest one before it.
                if session.active.is_some_and(|active| index <= active) {
                    active = origins.len() - 1;
                }
            }
        }
        for origin in origins {
            self.add_tab(origin, window, cx);
        }
        self.tabs.iter().for_each(SessionTab::wait);
        self.tabs.activate(active);
        self.scroll_to_active_tab();
    }

    /// Call it after each change of the tabs.
    pub(super) fn remember_tabs(&self, cx: &mut Context<Self>) {
        let Some(workspace) = self.stage.workspace() else {
            return;
        };
        // Without its session a tab would be a shell at the next start.
        let tabs = self.tabs.iter().enumerate();
        let tabs = tabs.filter(|(_, tab)| !tab.is_creating());
        let (places, tabs): (Vec<_>, Vec<_>) = tabs
            .map(|(index, tab)| (index, tab.origin.saved.clone()))
            .unzip();
        // The active tab, or the nearest one before it.
        let active = self.tabs.active().filter(|_| !tabs.is_empty());
        let active = active.map(|active| {
            let before = places.iter().filter(|place| **place <= active).count();
            before.saturating_sub(1)
        });
        workspace.update(cx, |workspace, cx| workspace.set_tabs(tabs, active, cx));
    }
}

/// None: the server is not in the tree any more, or it is a local shell.
fn origin(document: &Document, saved: &SavedTab) -> Option<Origin> {
    match saved {
        SavedTab::Server(id) => server_origin(document, *id),
        SavedTab::Address { host, port, .. } => Some(Origin {
            saved: saved.clone(),
            name: visible_text(host),
            host: Some(HostId::new(host, *port)),
        }),
        SavedTab::Tmux { server, session } => {
            let node = document.tree.get(*server);
            node.map(|_| session_origin(*server, session.clone()))
        }
        SavedTab::Local(_) => None,
    }
}

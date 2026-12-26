//! The tabs of the last time. They connect only when the user wants it.

use gpui_kit::{Context, Window};
use mrx_core::{Document, SavedTab};
use mrx_ssh::HostId;

use super::MainWindow;
use super::connect::server_origin;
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
            if let SavedTab::Local(_) = saved {
                self.not_shown.push((index, saved.clone()));
            } else if let Some(origin) = origin(document, saved) {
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
        let mut tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| tab.origin.saved.clone())
            .collect();
        let mut active = self.tabs.active();
        for (index, saved) in &self.not_shown {
            let index = (*index).min(tabs.len());
            tabs.insert(index, saved.clone());
            active = active.map(|active| active + usize::from(index <= active));
        }
        workspace.update(cx, |workspace, cx| workspace.set_tabs(tabs, active, cx));
    }
}

/// None: the server is not in the tree any more.
fn origin(document: &Document, saved: &SavedTab) -> Option<Origin> {
    match saved {
        SavedTab::Server(id) => server_origin(document, *id),
        SavedTab::Address { host, port, .. } => Some(Origin {
            saved: saved.clone(),
            name: visible_text(host),
            host: HostId::new(host, *port),
        }),
        SavedTab::Local(_) => None,
    }
}

//! The tree and the properties on the left, and what they want from the window.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};
use mrx_core::{AuthKind, NodeId, NodeKind};
use mrx_ssh::HostId;

use super::MainWindow;
use crate::connect_form::Target;
use crate::properties::Properties;
use crate::session_tab::SessionTab;
use crate::strings;
use crate::tree_view::{Selected, TreeRequest, TreeView};
use crate::workspace::{NotCleared, Workspace};

/// The left side. It has the names of the servers, so it is there only while the data is open.
pub(super) struct Side {
    pub tree: Entity<TreeView>,
    pub properties: Entity<Properties>,
}

impl Side {
    pub(super) fn new(
        workspace: &Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<MainWindow>,
    ) -> Self {
        let tree = cx.new(|cx| TreeView::new(workspace.clone(), window, cx));
        let properties = cx.new(|cx| Properties::new(workspace.clone(), window, cx));
        cx.subscribe_in(
            &tree,
            window,
            |main, _, request, window, cx| match *request {
                TreeRequest::Open(id) => main.fill_form(id, window, cx),
                TreeRequest::ReplaceKey(id) => main.replace_key_of(id, window, cx),
            },
        )
        .detach();
        let shown = properties.clone();
        cx.subscribe_in(&tree, window, move |_, _, Selected(id), window, cx| {
            shown.update(cx, |properties, cx| properties.show(*id, window, cx));
        })
        .detach();
        cx.subscribe_in(workspace, window, |_, _, NotCleared, window, cx| {
            window.push_notification(Notification::error(strings::NOT_CLEARED), cx);
        })
        .detach();
        Self { tree, properties }
    }
}

impl MainWindow {
    /// The address and the port of a server, with all that it needs for a login.
    fn target(&self, id: NodeId, cx: &Context<Self>) -> Option<Target> {
        let tree = &self.stage.workspace()?.read(cx).document.tree;
        let NodeKind::Server { host, .. } = &tree.get(id)?.kind else {
            return None;
        };
        let settings = tree.resolve(id)?;
        let key = match settings.auth.value {
            AuthKind::KeyFile => settings.key_files.value.into_iter().next(),
            AuthKind::Password => None,
        };
        Some(Target {
            host: host.clone(),
            port: settings.port.value,
            user: settings.user.value.unwrap_or_default(),
            key,
        })
    }

    /// Task 14 connects here, with the saved password. Until then the user types it.
    fn fill_form(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(target) = self.target(id, cx) {
            self.form
                .update(cx, |form, cx| form.fill(&target, window, cx));
        }
    }

    /// Only a connection finds out that a server has another key.
    fn replace_key_of(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.target(id, cx) else {
            return;
        };
        let host = HostId::new(&target.host, target.port);
        let is_changed = |tab: &&SessionTab| tab.host == host && tab.changed_key.is_some();
        let tab = self.tabs.iter().find(is_changed).map(|tab| tab.id);
        match tab {
            Some(tab) => self.ask_to_replace(tab, window, cx),
            None => {
                let text = strings::no_changed_key(&strings::address(&host));
                window.push_notification(Notification::info(text), cx);
            }
        }
    }

    /// Writes what was typed in the properties, before the window goes. `true`: this goes on,
    /// and then tries to close the window again.
    pub(super) fn finish_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(properties) = self.stage.properties().cloned() else {
            return false;
        };
        let main = cx.weak_entity();
        let then = Box::new(
            move |agreed: bool, window: &mut Window, cx: &mut gpui_kit::App| {
                if agreed {
                    let _ = main.update(cx, |main, cx| {
                        if main.may_close(window, cx) {
                            window.remove_window();
                        }
                    });
                }
            },
        );
        properties.update(cx, |properties, cx| properties.finish(then, window, cx))
    }

    /// Closes the window. The clipboard of Windows belongs to it, so a copied password goes
    /// first.
    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_password(cx);
        window.remove_window();
    }

    pub(super) fn clear_password(&self, cx: &mut Context<Self>) {
        if let Some(workspace) = self.stage.workspace() {
            workspace.update(cx, Workspace::clear_password_now);
        }
    }
}

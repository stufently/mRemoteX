//! The tree and the properties on the left, and what they want from the window.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};
use mrx_core::NodeId;
use mrx_ssh::HostId;

use super::MainWindow;
use super::agents::AgentTarget;
use crate::agents::Agents;
use crate::login_target::Target;
use crate::properties::{Properties, PropertiesRequest};
use crate::readable;
use crate::session_tab::SessionTab;
use crate::strings;
use crate::tmux::Sessions;
use crate::tree_view::{Selected, TreeRequest, TreeView};
use crate::workspace::{NotCleared, Workspace};

/// The left side. It has the names of the servers, so it is there only while the data is open.
pub(super) struct Side {
    pub tree: Entity<TreeView>,
    pub properties: Entity<Properties>,
    /// How high the two are, also while one or both are hidden.
    pub heights: Entity<ResizableState>,
    /// What the servers have.
    pub sessions: Entity<Sessions>,
    /// What the agents there do.
    pub agents: Entity<Agents>,
}

impl Side {
    pub(super) fn new(
        workspace: &Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<MainWindow>,
    ) -> Self {
        let sessions = cx.new(|_| Sessions::default());
        cx.subscribe_in(&sessions, window, |main, _, event, window, cx| {
            main.on_sessions_event(event, window, cx);
        })
        .detach();
        let agents = cx.new(|cx| Agents::new(sessions.clone(), workspace.clone(), cx));
        // The tabs show them.
        cx.observe_in(&agents, window, |main, _, window, cx| {
            main.update_alerts(window, cx);
            cx.notify();
        })
        .detach();
        let tree = cx.new(|cx| {
            let (workspace, sessions) = (workspace.clone(), sessions.clone());
            TreeView::new(workspace, sessions, agents.clone(), window, cx)
        });
        let properties = cx.new(|cx| Properties::new(workspace.clone(), window, cx));
        cx.subscribe_in(
            &tree,
            window,
            |main, _, request, window, cx| match *request {
                TreeRequest::Open(id) => main.open_server(id, window, cx),
                TreeRequest::ReplaceKey(id) => main.replace_key_of(id, window, cx),
                TreeRequest::OpenSession(server, key) => {
                    main.open_found_session(server, &key, window, cx);
                }
                TreeRequest::OpenAgent(server, key, pane) => {
                    main.go_to_agent(AgentTarget::Pane(server, key, pane), window, cx);
                }
                TreeRequest::OpenTab(id) => main.go_to_agent(AgentTarget::Tab(id), window, cx),
                TreeRequest::OpenWaiting(below) => main.go_to_waiting(Some(below), window, cx),
                TreeRequest::EndSession(server, key) => main.ask_to_end(server, key, window, cx),
                TreeRequest::NewSession(server) => main.new_session(server, window, cx),
                TreeRequest::AgentStatus(server) => main.set_up_agents(server, window, cx),
                TreeRequest::HideSide => main.hide_side(window, cx),
                TreeRequest::ShowSide => main.show_side(cx),
                TreeRequest::HideProperties => main.hide_properties(window, cx),
                TreeRequest::ShowProperties => main.show_properties(cx),
            },
        )
        .detach();
        cx.subscribe_in(
            &properties,
            window,
            |main, _, request, window, cx| match request {
                PropertiesRequest::Hide => main.hide_properties(window, cx),
                PropertiesRequest::Show => main.show_properties(cx),
            },
        )
        .detach();
        let shown = properties.clone();
        cx.subscribe_in(&tree, window, move |_, _, Selected(id), window, cx| {
            shown.update(cx, |properties, cx| properties.show(*id, window, cx));
        })
        .detach();
        cx.subscribe_in(workspace, window, |_, _, NotCleared, window, cx| {
            window.push_notification(readable::error(strings::NOT_CLEARED), cx);
        })
        .detach();
        Self {
            tree,
            properties,
            heights: cx.new(|_| ResizableState::default()),
            sessions,
            agents,
        }
    }
}

impl MainWindow {
    /// Only a connection finds out that a server has another key.
    fn replace_key_of(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.stage.workspace();
        let document = workspace.map(|workspace| &workspace.read(cx).document);
        let Some(target) = document.and_then(|document| Target::of(document, id)) else {
            return;
        };
        let host = HostId::new(&target.host, target.port);
        let is_changed = |tab: &&SessionTab| {
            tab.origin.host.as_ref() == Some(&host) && tab.changed_key.is_some()
        };
        let tab = self.tabs.iter().find(is_changed).map(|tab| tab.id);
        match tab {
            Some(tab) => self.ask_to_replace(tab, window, cx),
            None => {
                let text = strings::no_changed_key(&strings::address(&host));
                window.push_notification(readable::info(text), cx);
            }
        }
    }

    /// For a connection to this server: it must not go to the address from before the change.
    pub(super) fn finish_typing_for(
        &mut self,
        server: NodeId,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let properties = self.stage.properties();
        properties.is_some_and(|properties| properties.read(cx).counts_for(server, cx))
            && self.finish_typing(then, window, cx)
    }

    /// Writes what was typed in the properties. `true`: this goes on, and `then` tries again.
    /// It is not called if the text is refused.
    pub(super) fn finish_typing(
        &mut self,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(properties) = self.stage.properties().cloned() else {
            return false;
        };
        let main = cx.weak_entity();
        let then = Box::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
            let _ = main.update(cx, |main, cx| then(main, window, cx));
        });
        properties.update(cx, |properties, cx| properties.finish(then, window, cx))
    }

    /// Closes the window. The clipboard of Windows belongs to it, so a copied password goes
    /// first.
    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_password(cx);
        window.remove_window();
    }

    /// Also saves the open tabs, for the next start.
    pub(super) fn clear_password(&self, cx: &mut Context<Self>) {
        if let Some(workspace) = self.stage.workspace() {
            workspace.update(cx, Workspace::clear_password_now);
            workspace.update(cx, Workspace::save_session);
        }
    }
}

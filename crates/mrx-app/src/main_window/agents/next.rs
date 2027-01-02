//! "Next waiting agent".

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_agent::PaneId;
use mrx_core::NodeId;

use super::going::AgentTarget;
use super::same_server;
use crate::agents::waiting::Place;
use crate::main_window::{MainWindow, NextAgent};
use crate::{readable, strings};

impl MainWindow {
    pub(in crate::main_window) fn next_agent(
        &mut self,
        _: &NextAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_to_waiting(None, window, cx);
    }

    /// `below`: only on this server, or on those in this folder.
    pub(in crate::main_window) fn go_to_waiting(
        &mut self,
        below: Option<NodeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question is about something else.
        if window.has_active_dialog(cx) {
            return;
        }
        let Some(agents) = self.stage.agents() else {
            return;
        };
        let target = match agents.update(cx, |agents, cx| agents.next_waiting(below, cx)) {
            Some(Place::Tab(id)) => Some(AgentTarget::Tab(id)),
            Some(Place::Pane(pane)) => self.target_of(pane, cx),
            None => None,
        };
        match target {
            Some(target) => self.go_to_agent(target, window, cx),
            None => window.push_notification(readable::info(strings::NO_AGENT_WAITS), cx),
        }
    }

    /// All sessions of a group have the pane. One that a tab shows comes first.
    pub(in crate::main_window) fn target_of(
        &self,
        pane: PaneId,
        cx: &Context<Self>,
    ) -> Option<AgentTarget> {
        let document = &self.stage.workspace()?.read(cx).document;
        let is_open = |session| {
            let mut tabs = self.tabs.iter();
            tabs.any(|tab| {
                let shown = tab.shows().map(|(key, _)| key);
                shown == Some(session) && same_server(tab, document) == Some(pane.server)
            })
        };
        let sessions = self.stage.agents()?.read(cx).sessions_with(pane);
        let (session, target) = sessions.min_by_key(|(session, _)| !is_open(*session))?;
        Some(AgentTarget::Pane(pane.server, session, target))
    }
}

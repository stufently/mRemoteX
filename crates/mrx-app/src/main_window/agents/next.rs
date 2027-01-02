//! "Next waiting agent".

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_agent::PaneId;
use mrx_core::NodeId;

use super::going::AgentTarget;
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

    pub(in crate::main_window) fn target_of(
        &self,
        pane: PaneId,
        cx: &Context<Self>,
    ) -> Option<AgentTarget> {
        let (session, target) = self.stage.agents()?.read(cx).session_of(pane)?;
        Some(AgentTarget::Pane(pane.server, session, target))
    }
}

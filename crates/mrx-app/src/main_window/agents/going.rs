//! From a row or a message to the agent itself.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};
use mrx_core::{NodeId, SavedSession};
use mrx_tmux::SessionKey;
use mrx_tmux::pane::{PaneProblem, PaneTarget};

use crate::main_window::MainWindow;
use crate::question::{self, Question};
use crate::tmux::{Wanted, account, key};
use crate::visible::visible_text;
use crate::{readable, strings};

/// Where an agent is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgentTarget {
    /// In this session on the server.
    Pane(NodeId, SessionKey, PaneTarget),
    /// In a tab without tmux.
    Tab(u64),
}

impl MainWindow {
    /// Opens the session if no tab shows it. The pane comes to the front for everybody who looks
    /// at the session, so the user has to agree if others do.
    pub(in crate::main_window) fn go_to_agent(
        &mut self,
        target: AgentTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (server, key, pane) = match target {
            AgentTarget::Pane(server, key, pane) => (server, key, pane),
            AgentTarget::Tab(id) => {
                let index = self.tabs.iter().position(|tab| tab.id == id);
                if let Some(index) = index {
                    self.select_tab(index, window, cx);
                    self.scroll_to_active_tab();
                }
                return;
            }
        };
        let sessions = self.stage.sessions().map(|sessions| sessions.read(cx));
        let session = sessions.and_then(|sessions| sessions.saved(server, &key));
        let Some(session) = session else {
            return window.push_notification(readable::error(strings::AGENT_PANE_GONE), cx);
        };
        let shown = sessions.and_then(|sessions| sessions.at_stake(server, &key));
        if shown.is_none_or(|shown| shown.others == 0) {
            let wanted = Wanted::new(pane, false);
            return self.open_session_at(server, session, Some(wanted), window, cx);
        }
        let question = Question {
            title: strings::GO_TO_AGENT.into(),
            text: vec![strings::OTHERS_SEE_SESSION.into()],
            names: vec![strings::session_on(&session)],
            agree: ("agent-agree", strings::SWITCH_FOR_ALL),
        };
        let main = cx.weak_entity();
        question::ask(question, window, cx, move |yes, window, cx: &mut App| {
            if yes {
                let _ = main.update(cx, |main, cx| {
                    let wanted = Wanted::new(pane, true);
                    main.open_session_at(server, session, Some(wanted), window, cx);
                });
            }
        });
    }

    /// In the tab of the session. One that still connects does it later.
    pub(in crate::main_window) fn show_pane(
        &mut self,
        id: u64,
        server: NodeId,
        session: &SavedSession,
        wanted: Wanted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if !tab.is_connected() {
            return tab.want(wanted);
        }
        let Some(sessions) = self.stage.sessions().cloned() else {
            return;
        };
        let (key, pane) = (key(session), wanted.pane);
        let shown = sessions.update(cx, |sessions, cx| {
            sessions.show_pane(server, &account(session), key, pane, cx)
        });
        let name = visible_text(&session.name);
        cx.spawn_in(window, async move |main, cx| {
            let shown = shown.await.unwrap_or(Err(PaneProblem::Failed));
            let _ = main.update_in(cx, |main, window, cx| {
                let problem = match shown {
                    Ok(()) => return main.pane_is_shown(id, server, &key, pane, cx),
                    Err(PaneProblem::PaneGone) => strings::AGENT_PANE_GONE.to_owned(),
                    Err(PaneProblem::SessionGone) => strings::session_is_gone(&name),
                    Err(PaneProblem::Failed) => strings::AGENT_NOT_SHOWN.to_owned(),
                };
                window.push_notification(readable::error(problem), cx);
            });
        })
        .detach();
    }

    /// Call it when the client of a tab runs. It has begun with the pane, or that was wanted only
    /// after its command had gone out.
    pub(in crate::main_window) fn show_wanted_pane(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
        let tab = tab.filter(|tab| tab.is_connected());
        let Some((server, session, wanted)) = tab.and_then(|tab| tab.take_wanted()) else {
            return;
        };
        match wanted.is_sent {
            true => self.pane_is_shown(id, server, &key(&session), wanted.pane, cx),
            false => self.show_pane(id, server, &session, wanted, window, cx),
        }
    }

    fn pane_is_shown(
        &self,
        id: u64,
        server: NodeId,
        key: &SessionKey,
        pane: PaneTarget,
        cx: &mut Context<Self>,
    ) {
        if let Some(agents) = self.stage.agents() {
            agents.update(cx, |agents, cx| agents.brought(id, server, key, pane, cx));
        }
    }
}

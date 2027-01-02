//! What the agents in the tabs say about themselves.

mod going;
mod next;

pub(super) use going::AgentTarget;

use gpui_kit::{Context, Task, Window};
use mrx_core::{Document, NodeId};

use super::MainWindow;
use super::tmux::server_of;
use crate::agents::{Mark, Open, TabNow};
use crate::login_target::Target;
use crate::session_tab::SessionTab;
use crate::terminal_view::REPORT_PAUSE;

/// Passes each new report to the window. A hidden terminal looks at nothing, so this does not
/// depend on its view.
pub(super) fn hear(tab: &SessionTab, cx: &Context<MainWindow>) -> Task<()> {
    let (id, terminal) = (tab.id, tab.terminal());
    cx.spawn(async move |main, cx| {
        loop {
            terminal.agent.news().await;
            let update = main.update(cx, |main, cx| main.agent_reported(id, cx));
            if update.is_err() {
                return;
            }
            cx.background_executor().timer(REPORT_PAUSE).await;
        }
    })
}

/// The server can have got another address or user since the login of the tab, and what it says
/// now is about others.
fn same_server(tab: &SessionTab, document: &Document) -> Option<NodeId> {
    server_of(tab).filter(|server| {
        let target = Target::of(document, *server);
        target.map(|target| target.account()) == tab.account
    })
}

impl MainWindow {
    /// The agent of this tab has said something, perhaps the same as before, or it is gone.
    fn agent_reported(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        tab.take_report();
        let report = tab.agent().cloned();
        if let Some(agents) = self.stage.agents() {
            agents.update(cx, |agents, cx| agents.tab(id, report, cx));
        }
    }

    /// A person has typed something into this tab.
    pub(super) fn typed_into(&self, id: u64, cx: &mut Context<Self>) {
        if let Some(agents) = self.stage.agents() {
            agents.update(cx, |agents, cx| agents.typed(id, cx));
        }
    }

    /// Call it after each change of the tabs, of the one on the screen and of the active window.
    pub(super) fn sync_agents(&self, window: &Window, cx: &mut Context<Self>) {
        let (Some(workspace), Some(agents)) = (self.stage.workspace(), self.stage.agents()) else {
            return;
        };
        let document = &workspace.read(cx).document;
        let tabs = self.tabs.iter().filter(|tab| tab.is_connected());
        let tabs = tabs.map(|tab| TabNow {
            id: tab.id,
            title: tab.title.clone(),
            server: same_server(tab, document),
            session: tab.shows().map(|(key, _)| key),
            client: tab.client_pid(),
            has_agent: tab.agent().is_some(),
        });
        let open = Open {
            tabs: tabs.collect(),
            on_screen: self.on_screen().filter(|_| window.is_window_active()),
        };
        agents.update(cx, |agents, cx| agents.sync(open, cx));
    }

    /// Call it after the titles have changed without anything else.
    pub(super) fn name_tabs(&self, cx: &mut Context<Self>) {
        if let Some(agents) = self.stage.agents() {
            let titles = self.tabs.iter().map(|tab| (tab.id, &tab.title));
            agents.update(cx, |agents, cx| agents.name_tabs(titles, cx));
        }
    }

    /// None: no agent, or the tab has no connection that could say something.
    pub(super) fn agent_mark(&self, tab: &SessionTab, cx: &Context<Self>) -> Option<Mark> {
        let agents = self.stage.agents().filter(|_| tab.is_connected())?;
        let document = &self.stage.workspace()?.read(cx).document;
        let session = tab
            .shows()
            .and_then(|(key, _)| Some((same_server(tab, document)?, key)));
        agents.read(cx).of_tab(tab.id, session)
    }
}

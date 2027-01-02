//! What the agents in the tabs say about themselves.

mod going;
mod next;

pub(super) use going::AgentTarget;

use gpui_kit::{Context, Task, Window};
use mrx_core::{Document, NodeId, SavedTab};
use mrx_tmux::SessionKey;

use super::MainWindow;
use super::tmux::server_of;
use crate::agents::{Mark, Open, TabNow};
use crate::login_target::Target;
use crate::session_tab::SessionTab;
use crate::terminal_view::REPORT_PAUSE;
use crate::tmux::{account, key};
use crate::tree_view::RowId;

/// Passes each new report and message to the window. A hidden terminal looks at nothing, so this does not
/// depend on its view.
pub(super) fn hear(tab: &SessionTab, window: &Window, cx: &Context<MainWindow>) -> Task<()> {
    let (id, terminal) = (tab.id, tab.terminal());
    cx.spawn_in(window, async move |main, cx| {
        loop {
            terminal.agent.news().await;
            let update = main.update_in(cx, |main, window, cx| main.agent_reported(id, window, cx));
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
    /// The agent of this tab has said something, perhaps the same as before, or it is gone. Or
    /// another program has a message.
    fn agent_reported(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        // Before the report: the state that comes with a message has to be known.
        let message = tab.terminal().agent.take_message();
        if tab.terminal().agent.has_report() {
            tab.take_report();
            let report = tab.agent().cloned();
            if let Some(agents) = self.stage.agents() {
                agents.update(cx, |agents, cx| agents.tab(id, report, cx));
            }
        }
        // After the report: its state can say the same.
        if let Some(message) = message {
            self.message_arrived(id, message, window, cx);
        }
    }

    /// A person has typed something into this tab.
    pub(super) fn typed_into(&self, id: u64, cx: &mut Context<Self>) {
        if let Some(agents) = self.stage.agents() {
            agents.update(cx, |agents, cx| agents.typed(id, cx));
        }
    }

    /// What the tree marks as the place of the tab on the screen.
    fn current_row(&self, document: &Document) -> Option<RowId> {
        let tab = self.tabs.active_tab()?;
        let server = server_of(tab)?;
        Some(match &tab.origin.saved {
            // Also without a connection. The same numbers of another account are another session.
            SavedTab::Tmux { session, .. }
                if Target::of(document, server)
                    .is_some_and(|target| target.account() == account(session)) =>
            {
                RowId::Session(server, key(session))
            }
            SavedTab::Server(_) if same_server(tab, document).is_some() => {
                RowId::Tab(server, tab.id)
            }
            _ => RowId::Node(server),
        })
    }

    /// Call it after each change of the tabs, of the one on the screen and of the active window.
    pub(super) fn sync_agents(&self, window: &Window, cx: &mut Context<Self>) {
        let (Some(workspace), Some(agents)) = (self.stage.workspace(), self.stage.agents()) else {
            return;
        };
        let document = &workspace.read(cx).document;
        let current = self.current_row(document);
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
        if let Some(tree) = self.stage.tree() {
            tree.update(cx, |tree, cx| tree.show_current(current, cx));
        }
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
        agents.read(cx).of_tab(tab.id, self.session_in(tab, cx))
    }

    /// An agent in this tab surely says what it does.
    pub(super) fn has_status(&self, tab: &SessionTab, cx: &Context<Self>) -> bool {
        let agents = self.stage.agents().filter(|_| tab.is_connected());
        agents.is_some_and(|agents| {
            let session = self.session_in(tab, cx);
            agents.read(cx).has_status(tab.id, session)
        })
    }

    fn session_in(&self, tab: &SessionTab, cx: &Context<Self>) -> Option<(NodeId, SessionKey)> {
        let document = &self.stage.workspace()?.read(cx).document;
        let (key, _) = tab.shows()?;
        Some((same_server(tab, document)?, key))
    }
}

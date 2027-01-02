//! What the tabs and the list of the sessions tell each other.

use std::collections::BTreeSet;

use gpui_kit::{Context, Window};
use mrx_core::{Account, Document, NodeId, SavedTab};
use mrx_tmux::poll::Found;

use crate::login_target::Target;
use crate::logins::Who;
use crate::main_window::MainWindow;
use crate::session_tab::SessionTab;
use crate::tmux::{Conn, Line, Now, SessionsEvent, account};

/// The server of the tree. None: a quick connection or a local shell.
pub(in crate::main_window) fn server_of(tab: &SessionTab) -> Option<NodeId> {
    match tab.origin.saved {
        SavedTab::Server(server) | SavedTab::Tmux { server, .. } => Some(server),
        SavedTab::Address { .. } | SavedTab::Local(_) => None,
    }
}

impl MainWindow {
    pub(in crate::main_window) fn on_sessions_event(
        &mut self,
        event: &SessionsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SessionsEvent::OpenOwn(server) => self.open_own(*server, window, cx),
            SessionsEvent::Found(server, found) => {
                self.follow_sessions(*server, found, window, cx);
                self.sync_agents(window, cx);
                if let Some(agents) = self.stage.agents() {
                    agents.update(cx, |agents, cx| agents.updated(*server, found, cx));
                }
            }
        }
    }

    /// Call it after each change of the tabs and of the document. What waits for the end of a
    /// login goes on here.
    pub(in crate::main_window) fn sync_sessions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.note_refusals(cx);
        let (Some(workspace), Some(sessions)) = (self.stage.workspace(), self.stage.sessions())
        else {
            return;
        };
        let document = &workspace.read(cx).document;
        let with_tab = self.tabs.iter().filter(|tab| tab.is_connected());
        let servers: BTreeSet<_> = with_tab
            .filter_map(server_of)
            .chain(sessions.read(cx).servers())
            .collect();
        let now = servers.into_iter();
        let now = now.filter_map(|server| self.now(server, document));
        let now = now.collect();
        let sessions = sessions.clone();
        sessions.update(cx, |sessions, cx| sessions.sync(now, cx));
        let sessions = sessions.read(cx);
        let own = |server| sessions.own_number(server);
        self.logins.refusals.drop_own(own);
        self.sync_agents(window, cx);
        self.start_waiting(window, cx);
        self.update_alerts(window, cx);
    }

    /// None: the server is not in the tree any more.
    fn now(&self, server: NodeId, document: &Document) -> Option<Now> {
        let account = Target::of(document, server)?.account();
        // A client of tmux that begins or has ended needs its connection for itself, and then the
        // tab is not connected.
        let tabs = self.tabs.iter().filter(|tab| {
            let is_of_server = server_of(tab) == Some(server);
            is_of_server && tab.is_connected() && tab.account.as_ref() == Some(&account)
        });
        let (mut lines, mut open) = (Vec::new(), Vec::new());
        for tab in tabs {
            let conn = Conn::Tab {
                id: tab.id,
                attempt: tab.attempt,
            };
            let remote = tab.remote().cloned();
            let begins = tab.begins();
            lines.extend(remote.map(|remote| Line {
                conn,
                remote,
                begins,
            }));
            open.extend(tab.shows());
        }
        Some(Now {
            server,
            account,
            tabs: lines,
            open,
        })
    }

    /// The names of now, and the sessions that other keys of tmux have brought into the tabs.
    fn follow_sessions(
        &mut self,
        server: NodeId,
        found: &Found,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sessions = self.stage.sessions();
        let now = sessions.and_then(|sessions| sessions.read(cx).account(server).cloned());
        if now.is_some_and(|now| self.follow_clients(server, &now, found)) {
            self.remember_tabs(cx);
            self.sync_sessions(window, cx);
            cx.notify();
        }
    }

    /// `now` is the login that has found them. `true`: a tab has changed.
    pub(super) fn follow_clients(&mut self, server: NodeId, now: &Account, found: &Found) -> bool {
        let mut has_changed = false;
        for tab in self.tabs.iter_mut() {
            let is_of_server = matches!(&tab.origin.saved, SavedTab::Tmux { server: of, session }
                if *of == server && account(session) == *now);
            has_changed |= is_of_server && tab.follow(found);
        }
        has_changed
    }

    /// A tab begins to log in.
    pub(in crate::main_window) fn login_begins(&mut self, id: u64, cx: &Context<Self>) {
        let tab = self.tabs.iter().find(|tab| tab.id == id);
        let server = tab.and_then(server_of);
        let login = tab.and_then(|tab| tab.login.as_ref());
        let workspace = self.stage.workspace();
        let refusals = &mut self.logins.refusals;
        if let (Some(server), Some(login), Some(workspace)) = (server, login, workspace) {
            let document = &workspace.read(cx).document;
            let verdict = login.prompt.verdict.clone();
            refusals.started(Who::Tab(id), server, document, verdict);
        } else if let Some(account) = tab.and_then(|tab| tab.account.clone()) {
            // A quick connection. The same server of the tree waits for its end.
            refusals.queue.started(Who::Tab(id), account);
        }
    }

    /// Call it before a login is dropped and before anything that counts on the refusals.
    pub(in crate::main_window) fn note_refusals(&mut self, cx: &mut Context<Self>) {
        if let Some(workspace) = self.stage.workspace() {
            let document = &workspace.read(cx).document;
            self.logins.refusals.follow(document);
        }
        self.tell_stopped(cx);
    }
}

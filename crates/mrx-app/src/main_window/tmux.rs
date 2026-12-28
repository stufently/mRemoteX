//! Tabs with sessions of tmux: opening them, and what the window does between the steps.

mod ending;
mod monitor;
mod own;

use std::time::Duration;

use gpui_kit::{Context, Window};
use mrx_core::{NodeId, SavedSession, SavedTab};
use mrx_ssh::{Begin, ExecError, HostId};
use mrx_tmux::SessionKey;
use mrx_tmux::poll::Found;

use super::MainWindow;
use crate::login_target::Target;
use crate::session_tab::{Origin, SessionTab};
use crate::strings;
use crate::tmux::{self, Unknown, account, key};
use crate::visible::visible_text;

/// A command is lost a moment before its connection says why.
const REASON_LIMIT: Duration = Duration::from_secs(2);

impl MainWindow {
    /// A double click on a session of the tree.
    pub(super) fn open_found_session(
        &mut self,
        server: NodeId,
        key: &SessionKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sessions = self.stage.sessions();
        let session = sessions.and_then(|sessions| sessions.read(cx).saved(server, key));
        if let Some(session) = session {
            self.open_session(server, session, window, cx);
        }
    }

    /// It has one tab at most, which connects again if it is over.
    pub(super) fn open_session(
        &mut self,
        server: NodeId,
        session: SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        // The window shows the reason all the time.
        if self.stage.keys().is_none() {
            return;
        }
        let again = {
            let session = session.clone();
            move |main: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                main.open_session(server, session, window, cx);
            }
        };
        if self.finish_typing_for(server, again, window, cx) {
            return;
        }
        let mut tabs = self.tabs.iter().enumerate();
        let shown = tabs.find(|(_, tab)| shows(tab, server, &session));
        let shown = shown.map(|(index, tab)| (index, tab.id));
        drop(tabs);
        let id = match shown {
            Some((index, id)) => {
                self.tabs.activate(index);
                id
            }
            None => self.add_tab(session_origin(server, session.clone()), window, cx),
        };
        self.connect_tmux(id, server, &session, window, cx);
        self.show_new_tab(window, cx);
    }

    /// Does nothing while the tab has a connection. The numbers of a session mean something only
    /// to the login that has found it, so without that one nothing begins and no password goes
    /// anywhere.
    pub(super) fn connect_tmux(
        &mut self,
        id: u64,
        server: NodeId,
        session: &SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.tabs.iter().find(|tab| tab.id == id);
        let Some(tab) = tab.filter(|tab| tab.can_connect()) else {
            return;
        };
        let size = tab.measure().1;
        let workspace = self.stage.workspace();
        let target = workspace
            .and_then(|workspace| Target::of(&workspace.read(cx).document, server))
            .map(|now| now.account());
        let reason = match target {
            None => strings::SERVER_IS_GONE,
            Some(now) if now != account(session) => strings::ACCOUNT_CHANGED,
            Some(_) => match self.prepare(server, size, cx) {
                Ok((_, mut request, mut login)) => {
                    request.begin = Begin::Wait;
                    // It is for the shell of a server. Here it would go into a running program.
                    login.command = None;
                    self.start_session(id, request, login, window, cx);
                    return;
                }
                Err(problem) => strings::connect_problem(problem),
            },
        };
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.stop(reason, cx);
        }
    }

    /// The connection has no program: finds out what has become of the session.
    pub(super) fn look_for_session(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let attempt = tab.attempt;
        let Some((mark, answer)) = tab.look_for_session(cx) else {
            return;
        };
        let looking = cx.spawn_in(window, async move |main, cx| {
            let answer = answer.await.unwrap_or(Err(ExecError::Lost));
            if matches!(answer, Err(ExecError::Lost)) {
                cx.background_executor().timer(REASON_LIMIT).await;
            }
            let found = tmux::read(&mark, answer);
            let _ = main.update_in(cx, |main, window, cx| {
                main.on_sessions(id, attempt, found, window, cx);
            });
        });
        if let Some(tmux) = &mut tab.tmux {
            tmux.looking = Some(looking);
        }
    }

    fn on_sessions(
        &mut self,
        id: u64,
        attempt: u64,
        found: Result<Found, Unknown>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tab_in(id, attempt) {
            tab.on_sessions(found, cx);
            // The name can be another one.
            self.remember_tabs(cx);
            self.sync_sessions(cx);
            self.show_questions(window, cx);
            cx.notify();
        }
    }

    /// None: it is closed, or has another connection.
    pub(super) fn tab_in(&mut self, id: u64, attempt: u64) -> Option<&mut SessionTab> {
        let mut tabs = self.tabs.iter_mut();
        tabs.find(|tab| tab.id == id && tab.attempt == attempt)
    }
}

/// By its numbers and its login: a name can be given to another session.
fn shows(tab: &SessionTab, server: NodeId, session: &SavedSession) -> bool {
    matches!(&tab.origin.saved, SavedTab::Tmux { server: other, session: shown }
        if *other == server
            && key(shown) == key(session)
            && account(shown) == account(session))
}

pub(super) fn session_origin(server: NodeId, session: SavedSession) -> Origin {
    Origin {
        name: visible_text(&session.name),
        host: Some(HostId::new(&session.host, session.port)),
        saved: SavedTab::Tmux { server, session },
    }
}

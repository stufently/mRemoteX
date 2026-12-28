//! Tabs with sessions of tmux: opening them, and what the window does between the steps.

mod ending;
mod looking;
mod monitor;
mod own;

use gpui_kit::{Context, Window};
use mrx_core::{NodeId, SavedSession, SavedTab};
use mrx_ssh::{Begin, HostId};
use mrx_tmux::SessionKey;

use super::MainWindow;
use crate::login_target::Target;
use crate::session_tab::{Origin, SessionTab, TabState};
use crate::strings;
use crate::tmux::{account, key};
use crate::visible::visible_text;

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

    /// It has one tab, which connects again if it is over.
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
        // The keys of tmux can have brought it into a second one.
        let tabs = self.tabs.iter().enumerate();
        let shown = tabs
            .filter(|(_, tab)| shows(tab, server, &session))
            .min_by_key(|(_, tab)| match tab.state {
                TabState::Connected => 0,
                TabState::Connecting => 1,
                TabState::Waiting | TabState::Ended(_) => 2,
            })
            .map(|(index, tab)| (index, tab.id));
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

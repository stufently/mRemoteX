//! Tabs with sessions of tmux: opening them, and what the window does between the steps.

mod again;
mod asking;
mod choosing;
mod creating;
mod ending;
mod looking;
mod monitor;
mod own;
mod way;

pub(super) use again::failure;
use gpui_kit::{Context, Window};
pub(super) use monitor::server_of;
use mrx_core::{NodeId, SavedSession, SavedTab};
use mrx_ssh::{AuthMethod, Begin, ConnectRequest, HostId};
use mrx_term::GridSize;
use mrx_tmux::SessionKey;
pub(super) use mrx_tmux::watch::Begins;

use super::MainWindow;
use crate::login_target::Target;
use crate::logins::Who;
use crate::session_tab::{Login, Origin, SessionTab, TabState};
use crate::strings;
use crate::tmux::{self, Wanted, account, key};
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
        self.open_session_at(server, session, None, window, cx);
    }

    /// The same with a pane. None: the session stays as it is.
    pub(super) fn open_session_at(
        &mut self,
        server: NodeId,
        session: SavedSession,
        wanted: Option<Wanted>,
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
                main.open_session_at(server, session, wanted, window, cx);
            }
        };
        if self.finish_typing_for(server, again, window, cx) {
            return;
        }
        let id = match self.tab_with(server, &session) {
            Some((index, id)) => {
                self.tabs.activate(index);
                id
            }
            None => self.add_tab(session_origin(server, session.clone()), window, cx),
        };
        self.connect_tmux(id, server, Some(&session), Begins::ByPerson, window, cx);
        if let Some(wanted) = wanted {
            self.show_pane(id, server, &session, wanted, window, cx);
        }
        self.show_new_tab(window, cx);
    }

    /// The place and the id of the tab that shows the session. The keys of tmux can have brought it
    /// into a second one. A tab whose client has just ended shows nothing any more.
    fn tab_with(&self, server: NodeId, session: &SavedSession) -> Option<(usize, u64)> {
        let tabs = self.tabs.iter().enumerate();
        let shown = tabs
            .filter(|(_, tab)| shows(tab, server, session) && !tab.is_checking())
            .min_by_key(|(_, tab)| match tab.state {
                TabState::Connected => 0,
                TabState::Connecting => 1,
                TabState::Waiting | TabState::Ended(_) => 2,
            });
        shown.map(|(index, tab)| (index, tab.id))
    }

    /// Does nothing while the tab has a connection. Without a session it creates one. The numbers
    /// of a session mean something only to the login that has found it, so without that one
    /// nothing begins and no password goes anywhere.
    pub(super) fn connect_tmux(
        &mut self,
        id: u64,
        server: NodeId,
        session: Option<&SavedSession>,
        begins: Begins,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.tabs.iter().find(|tab| tab.id == id);
        let Some(tab) = tab.filter(|tab| tab.can_connect()) else {
            return;
        };
        let size = tab.measure().1;
        self.note_refusals(cx);
        match self.session_request(server, session, size, begins, cx) {
            Ok((request, login)) => {
                let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
                if let Some(tmux) = tab.and_then(|tab| tab.tmux.as_mut()) {
                    tmux.begins = begins;
                }
                self.start_session(id, request, login, window, cx);
            }
            Err(reason) => {
                self.logins.refusals.queue.drop(Who::Tab(id));
                if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.stop(reason, cx);
                }
            }
        }
    }

    /// An error: why not, as a sentence.
    fn session_request(
        &mut self,
        server: NodeId,
        session: Option<&SavedSession>,
        size: GridSize,
        begins: Begins,
        cx: &mut Context<Self>,
    ) -> Result<(ConnectRequest, Login), &'static str> {
        let workspace = self.stage.workspace().cloned();
        let workspace = workspace.ok_or(strings::SERVER_IS_GONE)?;
        let document = &workspace.read(cx).document;
        let now = Target::of(document, server).ok_or(strings::SERVER_IS_GONE)?;
        let account = now.account();
        if session.is_some_and(|session| account != tmux::account(session)) {
            return Err(strings::ACCOUNT_CHANGED);
        }
        let (_, mut request, mut login) = match self.prepare(server, size, cx) {
            Ok(prepared) => prepared,
            Err(problem) => return Err(self.explain(problem, cx)),
        };
        if let AuthMethod::Password(saved) = &mut request.auth
            && !self.logins.refusals.may_send_saved(&account, document)
        {
            if begins == Begins::Alone {
                return Err(strings::SAVED_PASSWORD_REFUSED);
            }
            // The user is asked at once.
            *saved = None;
        }
        request.begin = Begin::Wait;
        // It is for the shell of a server. Here it would go into a running program.
        login.command = None;
        Ok((request, login))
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

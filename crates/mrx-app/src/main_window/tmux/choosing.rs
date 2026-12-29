//! The list of the sessions of a server, before its tab has anything.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};
use mrx_core::{NodeId, SavedSession};
use mrx_tmux::SessionKey;

use super::monitor::server_of;
use super::{session_origin, shows};
use crate::choose_session::{self, Choice, Row};
use crate::login_target::Target;
use crate::main_window::MainWindow;
use crate::session_tab::SessionTab;
use crate::strings;
use crate::tmux::saved;
use crate::visible::visible_text;

impl MainWindow {
    /// Shows the list of the tab on the screen. It waits until nothing else is open, and the
    /// caller sees that nobody types in a field, or it would take the keyboard from there.
    pub(in crate::main_window) fn show_choice(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let tab = self.tabs.active_tab();
        let Some((tab, sessions)) = tab.and_then(|tab| Some((tab, tab.choices()?))) else {
            return;
        };
        let rows = sessions.iter().map(|session| Row {
            key: session.key,
            name: visible_text(&session.name).into(),
            caption: match Self::chosen(tab, &session.key) {
                Some((server, session)) if self.is_shown(server, &session) => {
                    Some(strings::SESSION_OPEN)
                }
                _ => (session.attached > 0).then_some(strings::SESSION_IN_USE),
            },
        });
        let (id, attempt) = (tab.id, tab.attempt);
        let main = cx.weak_entity();
        let then = move |choice, window: &mut Window, cx: &mut App| {
            let _ = main.update(cx, |main, cx| {
                main.on_choice((id, attempt), choice, window, cx);
            });
        };
        let dialog = choose_session::open(&tab.origin.name, rows.collect(), window, cx, then);
        self.choice = Some((id, attempt, dialog));
    }

    /// Closes the list when its tab has nothing to choose any more.
    pub(in crate::main_window) fn close_choice(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((id, attempt, _)) = &self.choice else {
            return;
        };
        let tab = self.tab_in(*id, *attempt);
        if tab.is_none_or(|tab| tab.choices().is_none())
            && let Some((_, _, dialog)) = self.choice.take()
        {
            dialog.close(window, cx);
        }
    }

    /// Ends the tabs that would choose on a connection to another login than the server has now.
    /// Call it before one of them goes on, also to a shell.
    pub(in crate::main_window) fn drop_old_choices(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let tabs = self.tabs.iter().filter(|tab| tab.is_choosing());
        let old = tabs.filter_map(|tab| Some((tab.id, self.why_old(tab, cx)?)));
        for (id, reason) in old.collect::<Vec<_>>() {
            if let Some(tab) = self.tab_of(id) {
                tab.stop(reason, cx);
                self.tab_is_over(id, None, window, cx);
                cx.notify();
            }
        }
    }

    /// Why the connection of this tab is not one to its server any more.
    fn why_old(&self, tab: &SessionTab, cx: &App) -> Option<&'static str> {
        let document = &self.stage.workspace()?.read(cx).document;
        match Target::of(document, server_of(tab)?) {
            None => Some(strings::SERVER_IS_GONE),
            Some(now) if tab.account != Some(now.account()) => Some(strings::ACCOUNT_CHANGED),
            Some(_) => None,
        }
    }

    /// The session with this key in the list of the tab, as it would be saved.
    fn chosen(tab: &SessionTab, key: &SessionKey) -> Option<(NodeId, SavedSession)> {
        let mut sessions = tab.choices()?.iter();
        let session = sessions.find(|session| session.key == *key)?;
        let session = saved(key, session.name.clone(), tab.account.clone()?);
        Some((server_of(tab)?, session))
    }

    fn is_shown(&self, server: NodeId, session: &SavedSession) -> bool {
        let tab = self.tab_with(server, session);
        let tab = tab.and_then(|(index, _)| self.tabs.iter().nth(index));
        tab.is_some_and(SessionTab::is_connected)
    }

    fn on_choice(
        &mut self,
        (id, attempt): (u64, u64),
        choice: Option<Choice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choice
            .take_if(|(tab, shown, _)| (*tab, *shown) == (id, attempt));
        let is_it = |tab: &SessionTab| (tab.id, tab.attempt) == (id, attempt);
        let index = {
            let mut tabs = self.tabs.iter();
            tabs.position(|tab| is_it(tab) && tab.choices().is_some())
        };
        let Some(index) = index else {
            return;
        };
        let Some(choice) = choice else {
            return self.close_tab(index, window, cx);
        };
        // Then the tab has no choices any more.
        self.drop_old_choices(window, cx);
        let Some(tab) = self.tab_of(id).filter(|tab| tab.choices().is_some()) else {
            return self.show_questions(window, cx);
        };
        match choice {
            Choice::Shell => tab.choose_shell(),
            Choice::Session(key) => {
                let Some((server, session)) = Self::chosen(tab, &key) else {
                    return;
                };
                let other = self.tab_with(server, &session);
                let other = other.and_then(|(index, _)| self.tabs.iter().nth(index));
                if other.is_some_and(|tab| !tab.can_connect()) {
                    self.close_tab(index, window, cx);
                    return self.open_session(server, session, window, cx);
                }
                // This one has a login already, and another could need another code.
                self.close_idle_tabs(server, &session, window, cx);
                if let Some(tab) = self.tab_of(id) {
                    tab.show_session(session_origin(server, session), cx);
                }
                self.look_for_session(id, window, cx);
                self.remember_tabs(cx);
            }
        }
        self.sync_sessions(window, cx);
        self.show_questions(window, cx);
        cx.notify();
    }

    /// Closes the tabs of the session that have no connection, also those that wait for their turn.
    fn close_idle_tabs(
        &mut self,
        server: NodeId,
        session: &SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_idle = |tab: &SessionTab| tab.can_connect() && shows(tab, server, session);
        let idle = |main: &Self| main.tabs.iter().position(is_idle);
        while let Some(index) = idle(self) {
            self.close_tab(index, window, cx);
        }
    }
}

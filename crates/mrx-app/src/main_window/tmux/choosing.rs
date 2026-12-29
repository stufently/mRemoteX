//! The list of the sessions of a server, before its tab has anything.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};
use mrx_core::{NodeId, SavedSession};
use mrx_tmux::SessionKey;

use super::monitor::server_of;
use super::session_origin;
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
            caption: match self.chosen(tab, &session.key) {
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
        let Some((id, attempt, dialog)) = self.choice else {
            return;
        };
        let tab = self.tab_in(id, attempt);
        if tab.is_none_or(|tab| tab.choices().is_none()) {
            self.choice = None;
            window.close_dialog_by_id(dialog, cx);
        }
    }

    /// Ends the tabs whose list is one of another login than the server has now.
    pub(in crate::main_window) fn drop_old_choices(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let tabs = self.tabs.iter().filter(|tab| tab.choices().is_some());
        let old = tabs.filter_map(|tab| Some((tab.id, self.why_old(tab, cx)?)));
        for (id, reason) in old.collect::<Vec<_>>() {
            self.stop_choosing(id, reason, window, cx);
        }
    }

    fn stop_choosing(&mut self, id: u64, reason: &str, window: &Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab_of(id) {
            tab.stop(reason, cx);
            self.tab_is_over(id, None, window, cx);
            cx.notify();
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
    fn chosen(&self, tab: &SessionTab, key: &SessionKey) -> Option<(NodeId, SavedSession)> {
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
        let tab = {
            let mut tabs = self.tabs.iter().enumerate();
            tabs.find(|(_, tab)| (tab.id, tab.attempt) == (id, attempt))
        };
        let Some((index, tab)) = tab.filter(|(_, tab)| tab.choices().is_some()) else {
            return;
        };
        match choice {
            None => return self.close_tab(index, window, cx),
            Some(_) if let Some(reason) = self.why_old(tab, cx) => {
                self.stop_choosing(id, reason, window, cx);
            }
            Some(Choice::Shell) => {
                if let Some(tab) = self.tab_of(id) {
                    tab.choose_shell();
                }
            }
            Some(Choice::Session(key)) => {
                let Some((server, session)) = self.chosen(tab, &key) else {
                    return;
                };
                if self.tab_with(server, &session).is_some() {
                    self.close_tab(index, window, cx);
                    return self.open_session(server, session, window, cx);
                }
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
}

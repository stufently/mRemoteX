//! The tabs: opening and closing them, and which one is shown.

use std::time::Instant;

use gpui_kit::{Context, Focusable as _, Window};
use mrx_ssh::{ConnectRequest, SessionEvent};

use super::listen::listen;
use super::{MainWindow, NextTab, PreviousTab};
use crate::session_tab::{Login, Origin, SessionTab, TabState};
use crate::terminal_view::{GridChanged, Reconnect};

impl MainWindow {
    /// Without a connection.
    pub(super) fn add_tab(
        &mut self,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> u64 {
        self.last_tab += 1;
        let id = self.last_tab;
        let tab = SessionTab::new(id, origin, self.grid, cx);
        cx.subscribe(&tab.view, |main, _, GridChanged(size), cx| {
            main.grid_changed(*size, cx);
        })
        .detach();
        cx.subscribe_in(
            &tab.view,
            window,
            move |main, _, _: &Reconnect, window, cx| {
                main.reconnect(id, window, cx);
            },
        )
        .detach();
        self.tabs.push(tab);
        id
    }

    /// The only place where a connection begins.
    pub(super) fn start_session(
        &mut self,
        id: u64,
        request: ConnectRequest,
        login: Login,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = self.stage.keys().cloned();
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
        // A session that is still there would end without a word.
        let (Some(keys), Some(tab)) = (keys, tab.filter(|tab| tab.can_connect())) else {
            return;
        };
        let events = tab.connect(request, login, &self.runtime, keys, self.prompt.clone(), cx);
        let attempt = tab.attempt;
        let tell =
            move |main: &mut Self, id, event, window: &mut Window, cx: &mut Context<Self>| {
                main.on_event_of(id, attempt, event, window, cx);
            };
        tab.events = Some(listen(events, id, tell, window, cx));
        self.remember_tabs(cx);
        cx.notify();
    }

    pub(super) fn show_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    /// `None` means that the session will not say anything more.
    pub(super) fn on_session_event(
        &mut self,
        id: u64,
        event: Option<SessionEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let login = tab.login.as_ref().map(|login| login.prompt.login);
        // The connection is there, without a program.
        let is_idle = matches!(
            event,
            Some(SessionEvent::LoggedIn | SessionEvent::Exited { .. })
        );
        let is_login = tab.is_login(event.as_ref());
        let changed = match event {
            Some(event) => tab.on_event(event, cx),
            None => {
                tab.on_silence(cx);
                None
            }
        };
        tab.update_title();
        let host = tab.origin.host.clone();
        if is_login && !tab.can_connect() {
            self.logged_in(id, cx);
            if let Some(host) = &host {
                self.key_is_trusted(host);
            }
        } else if tab.is_over() {
            if let Some(flood) = &mut self.flood {
                flood.tab_ended(id, Instant::now());
            }
            if let Some(login) = login {
                self.logins.end(login);
            }
        }
        if let (Some((old, new)), Some(host)) = (changed, host) {
            self.notices.changed(host, old, new);
        }
        if is_idle {
            self.look_for_session(id, window, cx);
        }
        self.show_questions(window, cx);
        cx.notify();
    }

    pub(super) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.close(index) {
            if let Some(flood) = &mut self.flood {
                flood.tab_ended(tab.id, Instant::now());
            }
            if let Some(login) = &tab.login {
                self.logins.end(login.prompt.login);
            }
        }
        self.show_active(window, cx);
        self.scroll_to_active_tab();
        self.show_questions(window, cx);
    }

    /// After a click on the tab. The bar itself brings that tab into view, together
    /// with a part of the next one.
    pub(super) fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate(index);
        self.show_active(window, cx);
        let active = self.tabs.active_tab();
        let waiting = active.filter(|tab| matches!(tab.state, TabState::Waiting));
        if let Some(id) = waiting.map(|tab| tab.id) {
            self.reconnect(id, window, cx);
        }
    }

    pub(super) fn move_tab(
        &mut self,
        from: usize,
        to: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.move_tab(from, to);
        self.show_active(window, cx);
    }

    pub(super) fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.next();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    pub(super) fn previous_tab(
        &mut self,
        _: &PreviousTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.prev();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    /// Only the active terminal draws. It gets the keyboard, or the form does.
    pub(super) fn show_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.tabs.active();
        for (index, tab) in self.tabs.iter().enumerate() {
            let visible = active == Some(index);
            tab.view
                .update(cx, |view, cx| view.set_visible(visible, cx));
        }
        self.focus_active(window, cx);
        self.remember_tabs(cx);
        cx.notify();
    }

    /// Not while somebody may be typing a password into the question of a login.
    pub(super) fn focus_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_waits = self.login_dialog.is_some();
        if self.focus_waits {
            return;
        }
        match self.tabs.active_tab() {
            Some(tab) => tab.view.focus_handle(cx).focus(window, cx),
            None => self.form.update(cx, |form, cx| form.focus(window, cx)),
        }
    }
}

//! The tabs: opening and closing them, and what their sessions say.

mod showing;

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, Window};
use mrx_ssh::{ConnectRequest, SessionEvent};

use super::MainWindow;
use super::agents::hear;
use super::listen::listen;
use super::tmux::failure;
use crate::logins::Who;
use crate::session_tab::{Login, Origin, SessionTab};
use crate::terminal_view::{GridChanged, HasCopied, Leave, Reconnect, Typed};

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
        let mut tab = SessionTab::new(id, origin, self.grid, cx);
        tab.agent_news = Some(hear(&tab, window, cx));
        cx.subscribe(&tab.view, |main, _, GridChanged(size), cx| {
            main.grid_changed(*size, cx);
        })
        .detach();
        cx.subscribe(&tab.view, move |main, _, _: &Typed, cx| {
            main.typed_into(id, cx);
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
        cx.subscribe_in(&tab.view, window, move |main, _, _: &Leave, window, cx| {
            let is_it = |tab: &SessionTab| tab.id == id && tab.can_connect();
            let index = main.tabs.iter().position(is_it);
            if let Some(index) = index {
                main.close_tab(index, window, cx);
            }
        })
        .detach();
        cx.subscribe_in(
            &tab.view,
            window,
            move |main, _, _: &HasCopied, window, cx| {
                main.server_has_copied(id, window, cx);
            },
        )
        .detach();
        self.follow_pictures(&tab, window, cx);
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
        let prompt = Arc::new(self.prompt.of_tab(id));
        let events = tab.connect(request, login, &self.runtime, keys, prompt, cx);
        let attempt = tab.attempt;
        let tell =
            move |main: &mut Self, id, event, window: &mut Window, cx: &mut Context<Self>| {
                main.on_event_of(id, attempt, event, window, cx);
            };
        tab.events = Some(listen(events, id, tell, window, cx));
        self.login_begins(id, cx);
        self.remember_tabs(cx);
        self.update_alerts(window, cx);
        cx.notify();
    }

    pub(super) fn show_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        // It belongs to the line, which the first tab takes away.
        if !self.has_quick_line() {
            self.address_problem = None;
        }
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
        self.note_refusals(cx);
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
        // What comes after the end says nothing new.
        let was_over = tab.can_connect();
        let failure = failure(event.as_ref(), tab.login.as_ref());
        let changed = match event {
            Some(event) => tab.on_event(event, cx),
            None => {
                tab.on_silence(cx);
                None
            }
        };
        tab.update_title();
        let (host, from) = (tab.origin.host.clone(), tab.comes_alone());
        if is_login && !tab.can_connect() {
            self.logins.refusals.queue.logged_in(Who::Tab(id));
            if let Some(tmux) = &mut tab.tmux {
                let now = cx.background_executor().now();
                tmux.again.retry.connected(now);
            }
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
            if !was_over {
                self.tab_is_over(id, failure, window, cx);
            }
        }
        if let (Some((old, new)), Some(host)) = (changed, host) {
            self.notices.changed(host, old, new, from);
        }
        if is_idle {
            self.look_for_session(id, window, cx);
        }
        self.sync_sessions(window, cx);
        self.show_wanted_pane(id, window, cx);
        self.show_questions(window, cx);
        cx.notify();
    }

    pub(super) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.note_refusals(cx);
        if let Some(tab) = self.tabs.close(index) {
            self.logins.refusals.queue.drop(Who::Tab(tab.id));
            self.notices.forget(tab.id);
            if let Some(flood) = &mut self.flood {
                flood.tab_ended(tab.id, Instant::now());
            }
            if let Some(login) = &tab.login {
                self.logins.end(login.prompt.login);
            }
        }
        // Without tabs the line is there anyway, and the next tab begins without it.
        self.quick_line &= self.tabs.active().is_some();
        self.sync_sessions(window, cx);
        self.show_active(window, cx);
        self.scroll_to_active_tab();
        self.show_questions(window, cx);
    }
}

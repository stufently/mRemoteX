//! Connections without a person: after a loss, after the start of the program, and only for the
//! list of the sessions. All of them wait in the queue of `Refusals` for their turn.

use gpui_kit::{Context, Window};
use mrx_core::SavedTab;
use mrx_ssh::{SessionEvent, SshError};
use mrx_tmux::retry::{Decision, Failure};

use super::Begins;
use crate::logins::{Question, Who};
use crate::main_window::MainWindow;
use crate::session_tab::{Login, TabState};
use crate::strings;
use crate::tmux::{OwnEnd, account};

/// What an event means for the next connection. `login` is the one that is still on its way.
/// None: a person has ended it, or the same would come again.
pub(in crate::main_window) fn failure(
    event: Option<&SessionEvent>,
    login: Option<&Login>,
) -> Option<Failure> {
    let question = login.map(|login| login.prompt.last_question());
    match event {
        Some(SessionEvent::Failed(error)) if is_loss(error) => match question {
            // Without a person this tab would ask the same all night. The others may go on.
            Some(Question::Open) => None,
            Some(Question::Cancelled) => Some(Failure::Login),
            Some(Question::None) | None => Some(Failure::Network),
        },
        Some(SessionEvent::Failed(_)) | None if login.is_some() => Some(Failure::Login),
        _ => None,
    }
}

/// The connection has failed, and not the login.
pub(super) fn is_loss(error: &SshError) -> bool {
    matches!(
        error,
        SshError::ConnectionLost | SshError::ConnectTimeout | SshError::Network(_)
    )
}

impl MainWindow {
    /// Call it once for each connection, when the tab has just come to its end.
    pub(in crate::main_window) fn tab_is_over(
        &mut self,
        id: u64,
        failure: Option<Failure>,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let (who, refusals) = (Who::Tab(id), &mut self.logins.refusals);
        if let Some(kind) = failure {
            refusals.failed(who, kind);
        }
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
        // Without a person nothing creates a session.
        let tab = tab.filter(|tab| !tab.is_creating());
        let again = tab.and_then(|tab| match &tab.state {
            TabState::Ended(reason) => Some((&mut tab.tmux.as_mut()?.again, reason)),
            _ => None,
        });
        if let Some((again, reason)) = again
            && failure == Some(Failure::Network)
            && !refusals.is_stopped(who)
        {
            let now = cx.background_executor().now();
            if let Decision::At(then) = again.retry.failed(Failure::Network, now) {
                let timer = cx.spawn_in(window, async move |main, cx| {
                    cx.background_executor().timer(then - now).await;
                    let _ = main.update_in(cx, |main, window, cx| {
                        main.wait_for_turn(id);
                        main.sync_sessions(window, cx);
                        cx.notify();
                    });
                });
                let why = reason.trim_end_matches('.').to_owned();
                again.pause(why, then, timer);
                return;
            }
        }
        refusals.queue.drop(who);
    }

    /// The tab connects as soon as no other login is in its way.
    pub(in crate::main_window) fn wait_for_turn(&mut self, id: u64) {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
        if let Some(tab) = tab.filter(|tab| tab.can_connect())
            && let SavedTab::Tmux { session, .. } = &tab.origin.saved
            && let Some(tmux) = &mut tab.tmux
        {
            tmux.again.wait_for_turn();
            let queue = &mut self.logins.refusals.queue;
            queue.want(Who::Tab(id), account(session));
        }
    }

    /// Those of the last time, first the one on the screen.
    pub(in crate::main_window) fn return_to_sessions(&mut self) {
        // The window shows the reason all the time.
        if self.stage.keys().is_none() {
            return;
        }
        let active = self.tabs.active_tab().map(|tab| tab.id);
        let tabs = self.tabs.iter().map(|tab| tab.id);
        let tabs: Vec<_> = active.into_iter().chain(tabs).collect();
        for id in tabs {
            self.wait_for_turn(id);
        }
    }

    /// Begins the logins whose turn has come. `sync_sessions` does it after each change.
    pub(super) fn start_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.make_way(cx);
        loop {
            let next = self.logins.refusals.queue.start();
            if next.is_empty() {
                return;
            }
            for who in next {
                let has_begun = match who {
                    Who::Tab(id) => self.connect_alone(id, window, cx),
                    Who::Own(number) => self.start_own(number, window, cx),
                };
                if !has_begun {
                    // Its place is free for the next one.
                    self.logins.refusals.queue.drop(who);
                }
            }
        }
    }

    /// Everything is as it was, and only what the user does counts for the window: no other tab
    /// is shown, and nothing takes the keyboard.
    fn connect_alone(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let tab = self.tabs.iter().find(|tab| tab.id == id);
        let saved = tab.map(|tab| tab.origin.saved.clone());
        if let Some(SavedTab::Tmux { server, session }) = saved {
            self.connect_tmux(id, server, Some(&session), Begins::Alone, window, cx);
        }
        let mut tabs = self.tabs.iter();
        tabs.any(|tab| tab.id == id && tab.login.is_some())
    }

    /// These do not connect without a person any more.
    pub(super) fn tell_stopped(&mut self, cx: &mut Context<Self>) {
        for who in self.logins.refusals.take_stopped() {
            cx.notify();
            match who {
                Who::Tab(id) => self.leave_to_a_person(id, cx),
                Who::Own(number) => {
                    let server = self.logins.refusals.server_of_own(number);
                    let sessions = self.stage.sessions().cloned();
                    if let Some((server, sessions)) = server.zip(sessions) {
                        sessions.update(cx, |sessions, cx| {
                            sessions.own_over(server, Some(number), OwnEnd::NeedsPerson, cx);
                        });
                    }
                }
            }
        }
    }

    fn leave_to_a_person(&mut self, id: u64, cx: &mut Context<Self>) {
        let mut tabs = self.tabs.iter_mut();
        // The others have a reason of their own.
        let Some(tab) = tabs.find(|tab| tab.id == id && tab.comes_back()) else {
            return;
        };
        let SavedTab::Tmux { session, .. } = &tab.origin.saved else {
            return;
        };
        let document = self.stage.workspace().map(|workspace| workspace.read(cx));
        let may_send = document.is_none_or(|workspace| {
            let refusals = &self.logins.refusals;
            refusals.may_send_saved(&account(session), &workspace.document)
        });
        tab.stop(
            match may_send {
                true => strings::ANOTHER_LOGIN_FAILED,
                false => strings::SAVED_PASSWORD_REFUSED,
            },
            cx,
        );
    }
}

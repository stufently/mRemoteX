//! Asking tmux for the session of a tab: before its client starts and after that has ended.

use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_ssh::ExecError;
use mrx_tmux::poll::Found;
use mrx_tmux::retry::Failure;

use super::monitor::server_of;
use crate::main_window::MainWindow;
use crate::tmux::{self, Unknown};
use crate::{readable, strings};

/// A command is lost a moment before its connection says why.
pub(super) const REASON_LIMIT: Duration = Duration::from_secs(2);
/// A server with room for one command can still have the poll for the tree when the client ends.
/// Then the tab asks once more after this time: a poll changes nothing on the server.
const ROOM_PAUSE: Duration = Duration::from_secs(1);

impl MainWindow {
    /// The connection has no program: finds out what has become of the session, or creates it.
    pub(in crate::main_window) fn look_for_session(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.is_creating() {
            return self.send_creation(id, window, cx);
        }
        let attempt = tab.attempt;
        let Some((mark, answer)) = tab.look_for_session(cx) else {
            return;
        };
        let is_check = tab.is_checking();
        let looking = cx.spawn_in(window, async move |main, cx| {
            let mut sent = (mark, answer.await.unwrap_or(Err(ExecError::Lost)));
            if is_check && matches!(sent.1, Err(ExecError::NoChannel)) {
                cx.background_executor().timer(ROOM_PAUSE).await;
                let again = main.update(cx, |main, _| main.tab_in(id, attempt)?.look_again());
                if let Ok(Some((mark, answer))) = again {
                    sent = (mark, answer.await.unwrap_or(Err(ExecError::Lost)));
                }
            }
            let (mark, answer) = sent;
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
        } else if let Some(choosing) = &mut tab.choosing {
            choosing.looking = Some(looking);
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
        self.drop_old_choices(window, cx);
        // Nobody can tell a dead connection from a slow server. After the end of the client the
        // user can have left the session, so there a person decides.
        let is_slow = matches!(found, Err(Unknown::Command(ExecError::Timeout)));
        let tab = self.tab_in(id, attempt);
        if let Some(tab) = tab.filter(|tab| !tab.can_connect()) {
            let place = server_of(tab).zip(tab.account.clone());
            // The other tabs can show other sessions than at the last look, and the list says so.
            if let (Some((server, account)), Ok(found)) = (place, &found) {
                self.follow_clients(server, &account, found);
            }
            let Some(tab) = self.tab_in(id, attempt) else {
                return;
            };
            let failure = (is_slow && !tab.is_checking()).then_some(Failure::Network);
            tab.on_sessions(found, cx);
            if tab.has_lost_pane() {
                window.push_notification(readable::error(strings::AGENT_PANE_GONE), cx);
            }
            if tab.is_over() {
                self.tab_is_over(id, failure, window, cx);
            }
            // The name can be another one.
            self.remember_tabs(cx);
            self.sync_sessions(window, cx);
            self.show_questions(window, cx);
            cx.notify();
        }
    }
}

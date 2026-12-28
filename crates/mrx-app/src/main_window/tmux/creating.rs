//! The tab that creates a session.

use gpui_kit::{Context, Window};
use mrx_core::NodeId;
use mrx_ssh::{ExecError, ExecOutput};
use mrx_tmux::Mark;

use super::Begins;
use super::looking::REASON_LIMIT;
use crate::login_target::Target;
use crate::main_window::MainWindow;
use crate::main_window::connect::server_origin;
use crate::new_session::Filled;
use crate::session_tab::SessionTab;
use crate::strings;
use crate::tmux::Creating;
use crate::visible::visible_text;

impl MainWindow {
    /// The user wants to go on in a tab that has not created its session.
    pub(in crate::main_window) fn go_on_creating(
        &mut self,
        id: u64,
        server: NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.tab_of(id).is_some_and(|tab| tab.may_create()) {
            true => self.connect_tmux(id, server, None, Begins::ByPerson, window, cx),
            false => self.ask_for_session(server, Some(id), window, cx),
        }
    }

    pub(super) fn tab_of(&mut self, id: u64) -> Option<&mut SessionTab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    /// In this tab, or in a new one. The connection of the last try is still good, unless the
    /// server has another account now.
    pub(super) fn create_session(
        &mut self,
        server: NodeId,
        tab: Option<u64>,
        filled: Filled,
        is_warned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = tab.filter(|id| self.tab_of(*id).is_some());
        let is_there = tab.is_some_and(|id| self.tab_of(id).is_some_and(|tab| !tab.can_connect()));
        let again = {
            let filled = filled.clone();
            move |main: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                main.create_session(server, tab, filled, is_warned, window, cx);
            }
        };
        if !is_there && self.finish_typing_for(server, again, window, cx) {
            return;
        }
        let workspace = self.stage.workspace().map(|workspace| workspace.read(cx));
        let document = workspace.map(|workspace| &workspace.document);
        let known = document.and_then(|document| {
            let command = filled
                .run
                .map(|agent| document.session.launch_command(agent));
            let command = command.unwrap_or_default().to_owned();
            let account = Target::of(document, server)?.account();
            Some((server_origin(document, server)?, account, command))
        });
        let Some((mut origin, account, command)) = known else {
            return self.server_is_gone(tab, cx);
        };
        origin.name = visible_text(&filled.name);
        let creating = Creating::new(filled, command, is_warned);
        let id = match tab {
            Some(id) => {
                // The name can be another one now.
                if let Some(tab) = self.tab_of(id) {
                    tab.origin = origin;
                }
                id
            }
            None => self.add_tab(origin, window, cx),
        };
        if let Some(tab) = self.tab_of(id) {
            tab.create(creating);
            // The next try of the user connects to the new one.
            if is_there && tab.account != Some(account) {
                tab.stop(strings::ACCOUNT_CHANGED, cx);
                self.tab_is_over(id, None, window, cx);
                self.sync_sessions(window, cx);
                return cx.notify();
            }
        }
        match is_there {
            true => self.send_creation(id, window, cx),
            false => self.connect_tmux(id, server, None, Begins::ByPerson, window, cx),
        }
        self.show_new_tab(window, cx);
    }

    /// The connection has no program yet.
    pub(super) fn send_creation(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab_of(id) else {
            return;
        };
        let attempt = tab.attempt;
        let Some((mark, answer)) = tab.send_creation(cx) else {
            return;
        };
        let waiting = cx.spawn_in(window, async move |main, cx| {
            let answer = answer.await.unwrap_or(Err(ExecError::Lost));
            if matches!(answer, Err(ExecError::Lost)) {
                cx.background_executor().timer(REASON_LIMIT).await;
            }
            let _ = main.update_in(cx, |main, window, cx| {
                main.on_created((id, attempt), &mark, answer, window, cx);
            });
        });
        if let Some(tmux) = self.tab_of(id).and_then(|tab| tab.tmux.as_mut()) {
            tmux.looking = Some(waiting);
        }
    }

    fn on_created(
        &mut self,
        (id, attempt): (u64, u64),
        mark: &Mark,
        answer: Result<ExecOutput, ExecError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tab_in(id, attempt).filter(|tab| !tab.can_connect()) else {
            return;
        };
        let created = tab.on_created(mark, answer, cx);
        if tab.is_over() {
            self.tab_is_over(id, None, window, cx);
        }
        if let Some((server, folder)) = created {
            if let Some(workspace) = self.stage.workspace() {
                workspace.update(cx, |workspace, cx| {
                    workspace.remember_folder(server, folder, cx);
                });
            }
            self.look_for_session(id, window, cx);
        }
        self.remember_tabs(cx);
        self.sync_sessions(window, cx);
        self.show_questions(window, cx);
        cx.notify();
    }
}

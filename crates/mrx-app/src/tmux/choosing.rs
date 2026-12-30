//! A tab of a server that shows the sessions there first. Until the user has chosen one, or a shell,
//! it is no tab of tmux: it is saved, ends and connects again like every other tab of a server.

use std::sync::Arc;

use gpui_kit::{App, Task};
use mrx_ssh::Program;
use mrx_tmux::poll::{Found, Session};
use mrx_tmux::watch::Begins;

use super::{Client, TmuxTab, Unknown};
use crate::session_tab::{Origin, SessionTab};
use crate::strings;

#[derive(Default)]
enum Step {
    #[default]
    Login,
    Looking,
    /// At least one. The user has to choose.
    Listed(Vec<Session>),
}

/// Of one connection. The names in it are nobody's business, so it has no `Debug`.
#[derive(Default)]
pub struct Choosing {
    step: Step,
    /// For the session that is chosen.
    pub client: Arc<Client>,
    /// Waits for the answer.
    pub looking: Option<Task<()>>,
}

impl Choosing {
    /// `false`: it has done so already.
    pub(super) fn looks(&mut self) -> bool {
        let is_first = matches!(self.step, Step::Login);
        if is_first {
            self.step = Step::Looking;
        }
        is_first
    }

    /// What the tab waits for.
    pub fn progress(&self) -> &'static str {
        match self.step {
            Step::Login => strings::CONNECTING,
            Step::Looking => strings::LOOKING_FOR_SESSIONS,
            Step::Listed(_) => strings::WAITING_FOR_ANSWER,
        }
    }
}

impl SessionTab {
    /// Whether the tab has logged in and has nothing on its connection yet.
    pub fn is_choosing(&self) -> bool {
        let choosing = self.choosing.as_ref();
        choosing.is_some_and(|choosing| !matches!(choosing.step, Step::Login))
    }

    /// The sessions for the list, as the server names them. None: there is nothing to choose.
    pub fn choices(&self) -> Option<&[Session]> {
        match &self.choosing.as_ref()?.step {
            Step::Listed(sessions) => Some(sessions),
            Step::Login | Step::Looking => None,
        }
    }

    /// Without a session, or without an answer that makes sense, the shell begins.
    pub(super) fn on_choices(&mut self, answer: Result<Found, Unknown>) {
        let Some(choosing) = &mut self.choosing else {
            return;
        };
        if !matches!(choosing.step, Step::Looking) {
            return;
        }
        match answer {
            Ok(found) if !found.sessions.is_empty() => {
                choosing.step = Step::Listed(found.sessions);
            }
            Ok(_) | Err(_) => self.choose_shell(),
        }
    }

    /// The tab is like every other one of a server now.
    pub fn choose_shell(&mut self) {
        if self.choosing.take().is_some()
            && let Some(remote) = self.remote()
        {
            remote.start(Program::LastShell);
        }
    }

    /// The tab is one of this session now, on the same connection, and has to look for it.
    pub fn show_session(&mut self, origin: Origin, cx: &App) {
        let Some(choosing) = self.choosing.take() else {
            return;
        };
        let mut tmux = TmuxTab {
            client: choosing.client,
            begins: Begins::ByPerson,
            ..TmuxTab::default()
        };
        tmux.again.retry.connected(cx.background_executor().now());
        self.tmux = Some(tmux);
        // It is for a shell.
        self.command = None;
        self.origin = origin;
        self.leave_agents_to_tmux();
        self.update_title();
    }
}

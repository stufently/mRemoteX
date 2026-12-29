//! What a tab is doing now, for the window and in words.

use std::time::Instant;

use gpui_kit::SharedString;
use mrx_tmux::watch::Begins;

use super::{SessionTab, TabState};
use crate::strings;

impl SessionTab {
    pub fn is_connected(&self) -> bool {
        matches!(self.state, TabState::Connected)
    }

    /// Commands of the load test go only to a shell: in a session of tmux an agent can read them.
    pub fn has_shell(&self) -> bool {
        self.is_connected() && self.tmux.is_none()
    }

    pub fn is_over(&self) -> bool {
        matches!(self.state, TabState::Ended(_))
    }

    /// There is no session, so a new one can start.
    pub fn can_connect(&self) -> bool {
        matches!(self.state, TabState::Waiting | TabState::Ended(_))
    }

    /// It has no connection now, but does not need a person for the next one.
    pub fn comes_back(&self) -> bool {
        let tmux = self.tmux.as_ref();
        self.can_connect() && tmux.is_some_and(|tmux| tmux.again.is_coming())
    }

    /// Who wanted its last connection.
    pub fn begins(&self) -> Begins {
        let tmux = self.tmux.as_ref();
        tmux.map_or(Begins::ByPerson, |tmux| tmux.begins)
    }

    /// The id, if nobody has wanted its last connection.
    pub fn comes_alone(&self) -> Option<u64> {
        (self.begins() == Begins::Alone).then_some(self.id)
    }

    /// Why it has no connection now, if it comes back by itself.
    pub fn why_it_comes_back(&self) -> Option<String> {
        let tmux = self.tmux.as_ref().filter(|_| self.can_connect());
        tmux.and_then(|tmux| tmux.again.why())
    }

    /// The line over the terminal.
    pub fn state_text(&self, now: Instant) -> SharedString {
        let (is_local, tmux) = (self.is_local(), self.tmux.as_ref());
        let coming = tmux.filter(|_| self.can_connect());
        if let Some(text) = coming.and_then(|tmux| tmux.again.text(now)) {
            return text.into();
        }
        match &self.state {
            TabState::Waiting if is_local => strings::SHELL_NOT_STARTED_YET.into(),
            TabState::Connecting if is_local => strings::LOOKING_FOR_SHELL.into(),
            TabState::Connected if is_local => strings::SHELL_RUNS.into(),
            TabState::Waiting => strings::NOT_CONNECTED_YET.into(),
            TabState::Connecting => match (tmux, &self.choosing) {
                (Some(tmux), _) => tmux.progress().into(),
                (None, Some(choosing)) => choosing.progress().into(),
                (None, None) => strings::CONNECTING.into(),
            },
            TabState::Connected => strings::CONNECTED.into(),
            TabState::Ended(reason) => reason.clone(),
        }
    }
}

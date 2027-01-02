//! What a tab with a session does between the login and the end.

use std::sync::Arc;

use gpui_kit::App;
use mrx_core::SavedTab;
use mrx_ssh::Program;
use mrx_tmux::poll::{self, Found};
use mrx_tmux::{Mark, SessionKey, Version, attach};

use super::losing::Losing;
use super::tab::Step;
use super::{Answer, Client, POLL_LIMITS, Unknown, key, new_mark};
use crate::session_tab::SessionTab;
use crate::strings;

impl SessionTab {
    /// The process of the client on the server.
    pub fn client_pid(&self) -> Option<u32> {
        self.tmux.as_ref()?.client.pid()
    }

    #[cfg(test)]
    pub fn shows_client(&self, pid: u32) {
        self.tmux.as_ref().unwrap().client.runs_as(pid);
    }

    /// The end of the last connection, on a thread of its own, does not change this client.
    #[cfg(test)]
    pub fn new_client(&mut self) {
        if let Some(tmux) = &mut self.tmux {
            tmux.client = Arc::default();
        }
        if let Some(choosing) = &mut self.choosing {
            choosing.client = Arc::default();
        }
    }

    /// The session that is on the screen, and its client.
    pub fn shows(&self) -> Option<(SessionKey, Arc<Client>)> {
        let tmux = self.tmux.as_ref().filter(|_| self.is_connected())?;
        Some((self.session_key()?, tmux.client.clone()))
    }

    pub fn session_key(&self) -> Option<SessionKey> {
        match &self.origin.saved {
            SavedTab::Tmux { session, .. } => Some(key(session)),
            _ => None,
        }
    }

    /// Without a client: asks tmux for its sessions.
    pub fn look_for_session(&mut self, cx: &mut App) -> Option<(Mark, Answer)> {
        self.remote()?;
        if let Some(choosing) = &mut self.choosing {
            if !choosing.looks() {
                return None;
            }
        } else {
            let tmux = self.tmux.as_mut()?;
            tmux.step = match tmux.step {
                Step::Login => Step::Looking,
                Step::Shown => Step::Checking,
                Step::Looking | Step::Asking(..) | Step::Checking => return None,
            };
        }
        let sent = self.send_poll();
        if sent.is_none() {
            self.end(strings::SESSION_BROKE.into(), strings::CLOSED_LINE, cx);
        }
        sent
    }

    /// After the end of the client. None: the tab does not wait for this any more.
    pub fn look_again(&self) -> Option<(Mark, Answer)> {
        self.is_checking().then(|| self.send_poll())?
    }

    pub fn is_checking(&self) -> bool {
        let tmux = self.tmux.as_ref();
        tmux.is_some_and(|tmux| matches!(tmux.step, Step::Checking))
    }

    fn send_poll(&self) -> Option<(Mark, Answer)> {
        let (remote, mark) = self.remote().zip(new_mark())?;
        let script = poll::script(&mark);
        let answer = remote.exec(script.command, script.stdin, POLL_LIMITS);
        Some((mark, answer))
    }

    pub fn on_sessions(&mut self, answer: Result<Found, Unknown>, cx: &mut App) {
        if self.choosing.is_some() {
            return self.on_choices(answer);
        }
        let Some((key, tmux)) = self.session_key().zip(self.tmux.as_ref()) else {
            return;
        };
        let (agreed, is_new) = (tmux.agreed, tmux.is_new);
        let is_first = matches!(tmux.step, Step::Looking);
        if !is_first && !matches!(tmux.step, Step::Checking) {
            return;
        }
        let found = match answer {
            Ok(found) => found,
            Err(problem) if is_first => return self.stop(strings::no_sessions(problem), cx),
            Err(_) => return self.stop(strings::SESSION_UNKNOWN, cx),
        };
        let Some(session) = found.sessions.iter().find(|session| session.key == key) else {
            let reason = match (is_first, is_new) {
                (false, _) => strings::SESSION_HAS_ENDED.to_owned(),
                (true, true) => strings::session_ended_at_once(&self.origin.name),
                (true, false) => strings::session_is_gone(&self.origin.name),
            };
            self.stop(&reason, cx);
            if let Some(tmux) = &mut self.tmux {
                tmux.is_gone = true;
            }
            return;
        };
        self.rename(&session.name);
        if !is_first {
            return self.end(strings::DETACHED.into(), strings::DETACHED_LINE, cx);
        }
        let wanted = self.tmux.as_mut().map(|tmux| tmux.find_wanted(session));
        let losing = Losing::of(&found, session, wanted == Some(true));
        if losing.is_within(agreed) {
            self.start_client(found.version, cx);
        } else if let Some(tmux) = &mut self.tmux {
            tmux.step = Step::Asking(losing);
        }
    }

    /// The user has to agree to this before the client starts.
    pub fn asks(&self) -> Option<Vec<&'static str>> {
        match self.tmux.as_ref()?.step {
            Step::Asking(losing) => Some(losing.texts()),
            _ => None,
        }
    }

    /// `true`: look for the session again. Much can have changed while the question was open.
    pub fn on_consent(&mut self, agreed: bool, cx: &mut App) -> bool {
        if let Some(tmux) = &mut self.tmux
            && let Step::Asking(losing) = tmux.step
        {
            if agreed {
                (tmux.agreed, tmux.step) = (tmux.agreed.and(losing), Step::Login);
                return true;
            }
            self.stop(strings::SESSION_LEFT_ALONE, cx);
        }
        false
    }

    fn start_client(&mut self, version: Version, cx: &mut App) {
        let (Some(key), Some(remote)) = (self.session_key(), self.remote().cloned()) else {
            return;
        };
        let (Some(mark), Some(tmux)) = (new_mark(), &mut self.tmux) else {
            return self.end(strings::SESSION_BROKE.into(), strings::CLOSED_LINE, cx);
        };
        tmux.step = Step::Shown;
        tmux.client.expect(&mark);
        let pane = tmux.send_wanted();
        let command = attach::command(&key, pane, &version, &mark);
        remote.start(Program::Command(command));
    }

    /// Ends with this reason, which is a sentence, and leaves the next step to a person.
    pub fn stop(&mut self, reason: &str, cx: &mut App) {
        let line = strings::reason_line(reason);
        self.end(reason.to_owned().into(), &line, cx);
    }
}

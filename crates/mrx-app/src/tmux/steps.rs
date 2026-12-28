//! What a tab with a session does between the login and the end.

use std::sync::Arc;

use gpui_kit::App;
use mrx_core::SavedTab;
use mrx_ssh::{ExecError, ExecOutput, Program};
use mrx_tmux::poll::{self, Found};
use mrx_tmux::{Mark, SessionKey, Version, attach};
use tokio::sync::oneshot;

use super::losing::Losing;
use super::tab::Step;
use super::{Client, POLL_LIMITS, Unknown, key, new_mark};
use crate::session_tab::SessionTab;
use crate::strings;
use crate::visible::visible_text;

type Answer = oneshot::Receiver<Result<ExecOutput, ExecError>>;

impl SessionTab {
    /// The process of the client on the server.
    pub fn client_pid(&self) -> Option<u32> {
        self.tmux.as_ref()?.client.pid()
    }

    #[cfg(test)]
    pub fn shows_client(&self, pid: u32) {
        self.tmux.as_ref().unwrap().client.runs_as(pid);
    }

    /// The session that is on the screen, and its client.
    pub fn shows(&self) -> Option<(SessionKey, Arc<Client>)> {
        let tmux = self.tmux.as_ref().filter(|_| self.is_connected())?;
        Some((self.session_key()?, tmux.client.clone()))
    }

    /// The answer to a poll that was not for this tab. A key of tmux can bring another session
    /// into its client, and then the tab is about that one. `true`: something has changed.
    pub fn follow(&mut self, found: &Found) -> bool {
        let Some(old) = self.session_key() else {
            return false;
        };
        let pid = self.client_pid().filter(|_| self.is_connected());
        let mut clients = found.clients.iter().flatten();
        let shown = clients.find(|(client, _)| Some(*client) == pid);
        let now = found.sessions.iter().find(|session| {
            let key = &session.key;
            let is_same_tmux =
                (key.server_pid, key.server_start) == (old.server_pid, old.server_start);
            match shown {
                // A number means something only to its own tmux.
                Some((_, id)) => is_same_tmux && key.id == *id,
                // Nobody knows what the client shows. Only the name can be new.
                None => *key == old,
            }
        });
        now.is_some_and(|now| {
            let is_other = now.key != old;
            if is_other
                && let SavedTab::Tmux { session, .. } = &mut self.origin.saved
                && let Some(tmux) = &mut self.tmux
            {
                (session.id, session.created) = (now.key.id, now.key.created);
                // The user has agreed to what the settings do to the other one.
                tmux.agreed = Losing::default();
            }
            self.rename(&now.name) || is_other
        })
    }

    fn session_key(&self) -> Option<SessionKey> {
        match &self.origin.saved {
            SavedTab::Tmux { session, .. } => Some(key(session)),
            _ => None,
        }
    }

    /// Without a client: asks tmux for its sessions.
    pub fn look_for_session(&mut self, cx: &mut App) -> Option<(Mark, Answer)> {
        self.remote()?;
        let tmux = self.tmux.as_mut()?;
        tmux.step = match tmux.step {
            Step::Login => Step::Looking,
            Step::Shown => Step::Checking,
            Step::Looking | Step::Asking(..) | Step::Checking => return None,
        };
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
        let Some((key, tmux)) = self.session_key().zip(self.tmux.as_ref()) else {
            return;
        };
        let (agreed, is_first) = (tmux.agreed, matches!(tmux.step, Step::Looking));
        if !is_first && !matches!(tmux.step, Step::Checking) {
            return;
        }
        let found = match answer {
            Ok(found) => found,
            Err(problem) if is_first => return self.stop(strings::no_sessions(problem), cx),
            Err(_) => return self.stop(strings::SESSION_UNKNOWN, cx),
        };
        let Some(session) = found.sessions.iter().find(|session| session.key == key) else {
            if !is_first {
                return self.stop(strings::SESSION_HAS_ENDED, cx);
            }
            self.stop(&strings::session_is_gone(&self.origin.name), cx);
            if let Some(tmux) = &mut self.tmux {
                tmux.is_gone = true;
            }
            return;
        };
        self.rename(&session.name);
        if !is_first {
            return self.end(strings::DETACHED.into(), strings::DETACHED_LINE, cx);
        }
        let losing = Losing::of(&found, session);
        if losing.is_within(agreed) {
            self.start_client(found.version, cx);
        } else if let Some(tmux) = &mut self.tmux {
            tmux.step = Step::Asking(losing);
        }
    }

    /// The user has to agree to this before the client starts.
    pub fn asks(&self) -> Option<&'static str> {
        match self.tmux.as_ref()?.step {
            Step::Asking(losing) => Some(losing.text()),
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
        remote.start(Program::Command(attach::command(&key, &version, &mark)));
    }

    /// Ends with this reason, which is a sentence, and leaves the next step to a person.
    pub fn stop(&mut self, reason: &str, cx: &mut App) {
        let line = strings::reason_line(reason);
        self.end(reason.to_owned().into(), &line, cx);
    }

    /// The name counts only for the screen. Anybody on the server can change it.
    fn rename(&mut self, name: &str) -> bool {
        let SavedTab::Tmux { session, .. } = &mut self.origin.saved else {
            return false;
        };
        let is_other = session.name != name;
        if is_other {
            name.clone_into(&mut session.name);
            self.origin.name = visible_text(name);
            self.update_title();
        }
        is_other
    }
}

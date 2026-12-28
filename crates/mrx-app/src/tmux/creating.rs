//! A tab that creates its session first. The script goes out once: after that only a person can
//! want another one, also when nobody knows what has become of the first.

use gpui_kit::App;
use mrx_tmux::Mark;
use mrx_tmux::create::{self, CreateProblem, NewSession};

use super::tab::TmuxTab;
use super::{Answer, POLL_LIMITS, new_mark};
use crate::new_session::Filled;
use crate::session_tab::SessionTab;
use crate::strings;

pub struct Creating {
    /// For the window, if it has to come again.
    pub(super) filled: Filled,
    /// The user knows that tmux there ends with its last window.
    pub(super) is_warned: bool,
    step: Step,
}

pub(super) enum Step {
    /// For the connection, as soon as it is there.
    Ready(NewSession),
    /// Nobody knows yet what the server has made of it.
    Sent,
    /// Nothing was created. `true`: the window has to come.
    Refused(bool),
    /// Nobody will ever know.
    Unknown,
}

impl Creating {
    /// `command` is typed into the shell of the session. Empty: nothing.
    pub fn new(filled: Filled, command: String, is_warned: bool) -> Self {
        let new = NewSession {
            name: filled.name.clone(),
            folder: filled.folder.clone(),
            command,
        };
        Self {
            filled,
            is_warned,
            step: Step::Ready(new),
        }
    }

    pub(super) fn progress(&self) -> &'static str {
        match self.step {
            Step::Ready(_) => strings::CONNECTING,
            Step::Sent | Step::Unknown => strings::CREATING_SESSION,
            Step::Refused(_) => strings::WAITING_FOR_ANSWER,
        }
    }

    pub(super) fn failed(&mut self, problem: Option<CreateProblem>, step: Step) {
        (self.filled.problem, self.step) = (problem, step);
    }
}

impl TmuxTab {
    /// The connection is over. `true`: nobody knows whether it has created the session.
    pub fn loses_creation(&mut self) -> bool {
        match &mut self.creating {
            Some(creating) if matches!(creating.step, Step::Sent) => {
                creating.failed(Some(CreateProblem::Unknown), Step::Unknown);
                true
            }
            _ => false,
        }
    }
}

impl SessionTab {
    pub(super) fn creating(&mut self) -> Option<&mut Creating> {
        self.tmux.as_mut()?.creating.as_mut()
    }

    /// Its session is not there yet, or nobody knows.
    pub fn is_creating(&self) -> bool {
        let tmux = self.tmux.as_ref();
        tmux.is_some_and(|tmux| tmux.creating.is_some())
    }

    /// Nothing was sent, so the next connection may create the session.
    pub fn may_create(&self) -> bool {
        self.step()
            .is_some_and(|step| matches!(step, Step::Ready(_)))
    }

    /// The tab was only for a session that was not created.
    pub fn is_refused(&self) -> bool {
        self.step()
            .is_some_and(|step| matches!(step, Step::Refused(_)))
    }

    pub fn wants_window(&self) -> bool {
        self.step()
            .is_some_and(|step| matches!(step, Step::Refused(true)))
    }

    pub(super) fn step(&self) -> Option<&Step> {
        Some(&self.tmux.as_ref()?.creating.as_ref()?.step)
    }

    /// For the window, which comes now.
    pub fn take_filled(&mut self) -> Option<Filled> {
        let creating = self.creating()?;
        if let Step::Refused(wants_window) = &mut creating.step {
            *wants_window = false;
        }
        Some(creating.filled.clone())
    }

    /// The tab is for this session from now on.
    pub fn create(&mut self, creating: Creating) {
        self.tmux.get_or_insert_default().creating = Some(creating);
    }

    /// Sends the script. None: it was sent before, or cannot be.
    pub fn send_creation(&mut self, cx: &mut App) -> Option<(Mark, Answer)> {
        let ready = self.remote().cloned().zip(new_mark());
        let creating = self.creating()?;
        let step = std::mem::replace(&mut creating.step, Step::Refused(false));
        let Step::Ready(new) = step else {
            creating.step = step;
            return None;
        };
        let Some((remote, mark)) = ready else {
            self.stop(strings::SESSION_BROKE, cx);
            return None;
        };
        match create::script(&new, &mark) {
            Ok(script) => {
                creating.step = Step::Sent;
                let answer = remote.exec(script.command, script.stdin, POLL_LIMITS);
                Some((mark, answer))
            }
            Err(problem) => {
                creating.failed(Some(problem), Step::Refused(true));
                None
            }
        }
    }
}

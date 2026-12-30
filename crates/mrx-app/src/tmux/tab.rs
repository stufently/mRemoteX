//! How far a tab is with its session.

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::Task;
use mrx_core::SavedTab;
use mrx_tmux::watch::Begins;

use super::Client;
use super::again::Again;
use super::creating::Creating;
use super::losing::Losing;
use super::wanted::Wanted;
use crate::strings;

/// What comes next on the connection.
#[derive(Default)]
pub(super) enum Step {
    /// Nobody has asked tmux yet, or not since the user has agreed.
    #[default]
    Login,
    /// The first answer about the sessions.
    Looking,
    /// The user, about these settings.
    Asking(Losing),
    /// The client begins or runs.
    Shown,
    /// The client has ended. The answer about what is left.
    Checking,
}

/// Nobody saves it: after the next start the user is asked again.
#[derive(Default)]
pub struct TmuxTab {
    pub(super) step: Step,
    /// What the user knows of, and wants the session nevertheless.
    pub(super) agreed: Losing,
    pub(super) client: Arc<Client>,
    /// There is no session yet.
    pub(super) creating: Option<Creating>,
    /// This connection has created the session.
    pub(super) is_new: bool,
    /// Waits for the answer.
    pub looking: Option<Task<()>>,
    /// The session was created, but not all of it was done. Told until a connection that has
    /// shown the session ends.
    pub incomplete: bool,
    /// This connection has shown the session.
    pub was_shown: bool,
    /// There was no such session, when the tab wanted to show it or after its client had ended.
    pub is_gone: bool,
    /// When it connects again by itself.
    pub again: Again,
    /// Who wanted the last connection.
    pub begins: Begins,
    pub(super) wanted: Option<Wanted>,
    /// Nobody has told it yet.
    pub(super) has_lost_pane: bool,
}

impl TmuxTab {
    /// None: this tab is for something else.
    pub fn of(saved: &SavedTab) -> Option<Self> {
        matches!(saved, SavedTab::Tmux { .. }).then(Self::default)
    }

    /// For a new connection.
    pub fn begin(&mut self) -> Arc<Client> {
        (self.step, self.is_gone) = (Step::Login, false);
        self.again.leave_to_a_person();
        self.client = Arc::default();
        self.client.clone()
    }

    /// The connection is over. Whether another one comes by itself is decided after that.
    pub fn end(&mut self, now: Instant) {
        self.again.retry.ended(now);
        self.client.leave();
        (self.step, self.looking, self.wanted) = (Step::Login, None, None);
        (self.is_gone, self.is_new) = (false, false);
        self.incomplete &= !std::mem::take(&mut self.was_shown);
        self.again.leave_to_a_person();
    }

    /// What the tab waits for.
    pub fn progress(&self) -> &'static str {
        if let Some(creating) = &self.creating {
            return creating.progress();
        }
        match self.step {
            Step::Login | Step::Shown => strings::CONNECTING,
            Step::Looking => strings::LOOKING_FOR_SESSION,
            Step::Asking(..) => strings::WAITING_FOR_ANSWER,
            Step::Checking => strings::LOOKING_AFTER_SESSION,
        }
    }
}

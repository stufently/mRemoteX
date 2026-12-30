//! The pane that a tab has to show as soon as it can.

use mrx_core::{NodeId, SavedSession, SavedTab};
use mrx_tmux::pane::PaneTarget;
use mrx_tmux::poll::Session;

use super::tab::TmuxTab;
use crate::session_tab::SessionTab;

#[derive(Clone, Copy)]
pub struct Wanted {
    pub pane: PaneTarget,
    /// The user knows that others see it, too.
    is_agreed: bool,
    /// The command of the client has it.
    pub is_sent: bool,
}

impl Wanted {
    pub fn new(pane: PaneTarget, is_agreed: bool) -> Self {
        Self {
            pane,
            is_agreed,
            is_sent: false,
        }
    }
}

impl TmuxTab {
    /// By the last answer, just before the client starts. `true`: others see the session.
    pub(super) fn find_wanted(&mut self, session: &Session) -> bool {
        let Some(wanted) = &mut self.wanted else {
            return false;
        };
        let mut panes = session.panes.iter();
        match panes.find(|found| found.pane == wanted.pane.pane) {
            Some(found) => {
                wanted.pane.window = found.window;
                session.attached > 0
            }
            None => {
                (self.wanted, self.has_lost_pane) = (None, true);
                false
            }
        }
    }

    pub(super) fn send_wanted(&mut self) -> Option<PaneTarget> {
        let wanted = self.wanted.as_mut()?;
        wanted.is_sent = true;
        Some(wanted.pane)
    }
}

impl SessionTab {
    /// Only for the connection that has begun: a later one shows the session as it is.
    pub fn want(&mut self, wanted: Wanted) {
        let connects = !self.can_connect();
        if let Some(tmux) = self.tmux.as_mut().filter(|_| connects) {
            tmux.agreed.switch_others(wanted.is_agreed);
            tmux.wanted = Some(wanted);
        }
    }

    pub fn take_wanted(&mut self) -> Option<(NodeId, SavedSession, Wanted)> {
        let wanted = self.tmux.as_mut()?.wanted.take()?;
        match &self.origin.saved {
            SavedTab::Tmux { server, session } => Some((*server, session.clone(), wanted)),
            _ => None,
        }
    }

    /// The pane had gone before the client started. Says it once.
    pub fn has_lost_pane(&mut self) -> bool {
        let tmux = self.tmux.as_mut();
        tmux.is_some_and(|tmux| std::mem::take(&mut tmux.has_lost_pane))
    }
}

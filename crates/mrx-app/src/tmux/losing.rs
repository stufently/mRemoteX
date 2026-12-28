//! What a user must know before a client starts.

use mrx_tmux::poll::{Found, Session};

/// Settings of tmux that end sessions when the last window on them closes.
#[derive(Clone, Copy, Default)]
pub struct Losing {
    /// Of this session.
    destroy_unattached: bool,
    /// Of tmux, with all sessions.
    exit_unattached: bool,
}

impl Losing {
    /// What tmux does not say could end the sessions, so the user hears of it, too.
    pub fn of(found: &Found, session: &Session) -> Self {
        Self {
            destroy_unattached: session.destroy_unattached,
            exit_unattached: found.exit_unattached != Some(false),
        }
    }

    pub fn is_within(self, agreed: Self) -> bool {
        (agreed.destroy_unattached || !self.destroy_unattached)
            && (agreed.exit_unattached || !self.exit_unattached)
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            destroy_unattached: self.destroy_unattached || other.destroy_unattached,
            exit_unattached: self.exit_unattached || other.exit_unattached,
        }
    }
}

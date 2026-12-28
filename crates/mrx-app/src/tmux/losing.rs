//! What a user must know before a client starts.

use mrx_tmux::poll::{Found, Session};

use crate::strings;

/// Settings of tmux that end sessions when the last window on them closes.
#[derive(Clone, Copy, Default)]
pub struct Losing {
    /// Of this session.
    destroy_unattached: bool,
    /// Of tmux, with all sessions.
    exit_unattached: Exit,
}

/// More is worse: who has agreed to one of them has agreed to those before it.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Exit {
    #[default]
    Off,
    /// tmux does not say it.
    Unknown,
    On,
}

impl Losing {
    /// The window for a new session has told that tmux ends with its last window.
    pub fn exits() -> Self {
        Self {
            destroy_unattached: false,
            exit_unattached: Exit::On,
        }
    }

    pub fn of(found: &Found, session: &Session) -> Self {
        Self {
            destroy_unattached: session.destroy_unattached,
            exit_unattached: match found.exit_unattached {
                Some(false) => Exit::Off,
                None => Exit::Unknown,
                Some(true) => Exit::On,
            },
        }
    }

    pub fn text(self) -> &'static str {
        match self.destroy_unattached || self.exit_unattached == Exit::On {
            true => strings::SESSION_WILL_END,
            false => strings::SESSION_CAN_END,
        }
    }

    pub fn is_within(self, agreed: Self) -> bool {
        self.destroy_unattached <= agreed.destroy_unattached
            && self.exit_unattached <= agreed.exit_unattached
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            destroy_unattached: self.destroy_unattached || other.destroy_unattached,
            exit_unattached: self.exit_unattached.max(other.exit_unattached),
        }
    }
}

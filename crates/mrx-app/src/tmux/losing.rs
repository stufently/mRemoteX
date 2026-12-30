//! What a user must know before a client starts.

use mrx_tmux::poll::{Found, Session};

use crate::strings;

/// Settings of tmux that end sessions when the last window on them closes, and the pane that others
/// lose from their screen.
#[derive(Clone, Copy, Default)]
pub struct Losing {
    /// Of this session.
    destroy_unattached: bool,
    /// Of tmux, with all sessions.
    exit_unattached: Exit,
    /// Others see the session, and it is going to show another pane.
    switches_others: bool,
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
            exit_unattached: Exit::On,
            ..Self::default()
        }
    }

    pub fn of(found: &Found, session: &Session, switches_others: bool) -> Self {
        Self {
            destroy_unattached: session.destroy_unattached,
            exit_unattached: match found.exit_unattached {
                Some(false) => Exit::Off,
                None => Exit::Unknown,
                Some(true) => Exit::On,
            },
            switches_others,
        }
    }

    /// A consent to this counts for one time.
    pub fn switch_others(&mut self, is_agreed: bool) {
        self.switches_others = is_agreed;
    }

    pub fn texts(self) -> Vec<&'static str> {
        let end = match (self.destroy_unattached, self.exit_unattached) {
            (true, _) | (_, Exit::On) => Some(strings::SESSION_WILL_END),
            (false, Exit::Unknown) => Some(strings::SESSION_CAN_END),
            (false, Exit::Off) => None,
        };
        let others = self.switches_others.then_some(strings::OTHERS_SEE_SESSION);
        end.into_iter().chain(others).collect()
    }

    pub fn is_within(self, agreed: Self) -> bool {
        self.destroy_unattached <= agreed.destroy_unattached
            && self.exit_unattached <= agreed.exit_unattached
            && self.switches_others <= agreed.switches_others
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            destroy_unattached: self.destroy_unattached || other.destroy_unattached,
            exit_unattached: self.exit_unattached.max(other.exit_unattached),
            switches_others: self.switches_others || other.switches_others,
        }
    }
}

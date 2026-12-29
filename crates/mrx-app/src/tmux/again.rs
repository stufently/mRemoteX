//! A tab that connects without a person: when, and what it says until then.

use std::time::Instant;

use gpui_kit::Task;
use mrx_tmux::retry::Retry;

use crate::strings;

#[derive(Default)]
pub struct Again {
    pub retry: Retry,
    next: Next,
}

#[derive(Default)]
enum Next {
    /// Only a person begins, or the tab has a connection.
    #[default]
    Person,
    Pause {
        why: String,
        until: Instant,
        _timer: Task<()>,
    },
    /// Other logins are before it. None: it had no connection yet.
    Turn { why: Option<String> },
}

impl Again {
    /// `why` is a sentence without its full stop. The timer has to call `wait_for_turn`.
    pub fn pause(&mut self, why: String, until: Instant, timer: Task<()>) {
        self.next = Next::Pause {
            why,
            until,
            _timer: timer,
        };
    }

    pub fn wait_for_turn(&mut self) {
        let why = match std::mem::take(&mut self.next) {
            Next::Pause { why, .. } => Some(why),
            Next::Turn { why } => why,
            Next::Person => None,
        };
        self.next = Next::Turn { why };
    }

    pub fn leave_to_a_person(&mut self) {
        self.next = Next::Person;
    }

    pub fn is_coming(&self) -> bool {
        !matches!(self.next, Next::Person)
    }

    /// The state of the tab. None: it does not connect by itself.
    pub fn text(&self, now: Instant) -> Option<String> {
        match &self.next {
            Next::Person => None,
            Next::Pause { why, until, .. } => {
                let left = until.saturating_duration_since(now);
                let seconds = left.as_millis().div_ceil(1000);
                Some(strings::trying_again(why, seconds))
            }
            Next::Turn { why: Some(why) } => Some(strings::turn_after(why)),
            Next::Turn { why: None } => Some(strings::WAITING_FOR_TURN.into()),
        }
    }

    /// The part of the text that stays the same until the next try.
    pub fn why(&self) -> Option<String> {
        match &self.next {
            Next::Pause { why, .. } | Next::Turn { why: Some(why) } => Some(format!("{why}.")),
            Next::Person | Next::Turn { why: None } => None,
        }
    }
}

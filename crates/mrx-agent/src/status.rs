//! What an agent reports and what is shown of it.

use std::fmt::{Debug, Formatter, Result};

use mrx_core::Agent;

/// Digits of a stamp: nanoseconds since 1970.
const STAMP_DIGITS: usize = 19;

/// There is no `Ord`: it would also compare the reasons. `summary` knows the order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Status {
    NeedsInput(Option<Reason>),
    Error,
    Working,
    Done,
    Idle,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reason {
    Permission,
    Question,
    Auth,
}

/// Who has brought a report. The rules differ, and the report alone does not tell.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Source {
    /// A hook of the agent, through an option of the pane. Each event has a stamp.
    Hook,
    /// tmux 3.9 itself, which reads what the agent tells its terminal. It has no stamps.
    Tmux,
    /// The output of a tab without tmux. No stamps, and nobody sees there that an agent is gone.
    Tab,
}

/// When an event has happened, by the clock of the server. All have the same length, so the text
/// has the order of the time.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Stamp(String);

impl Stamp {
    pub fn new(text: &str) -> Option<Self> {
        let good = text.len() == STAMP_DIGITS && text.bytes().all(|byte| byte.is_ascii_digit());
        good.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn nanos(&self) -> u128 {
        // Only digits, see `new`.
        self.0.parse().unwrap_or_default()
    }
}

/// A report as it has come.
#[derive(Clone, PartialEq, Eq)]
pub struct Raw {
    pub source: Source,
    pub status: Status,
    /// The agent itself does not know whether a person is asked.
    pub maybe: bool,
    pub stamp: Option<Stamp>,
    pub message: Option<String>,
}

/// What a person sees.
#[derive(Clone, PartialEq, Eq)]
pub struct Shown {
    pub agent: Agent,
    pub status: Status,
    /// Pale on the screen, never counted and never a reason for a notification.
    pub guess: bool,
    pub message: Option<String>,
}

/// Of the message only whether there is one: it can have the text of a command.
impl Debug for Raw {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("Raw")
            .field("source", &self.source)
            .field("status", &self.status)
            .field("maybe", &self.maybe)
            .field("stamp", &self.stamp)
            .field("has_message", &self.message.is_some())
            .finish()
    }
}

impl Debug for Shown {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("Shown")
            .field("agent", &self.agent)
            .field("status", &self.status)
            .field("guess", &self.guess)
            .field("has_message", &self.message.is_some())
            .finish()
    }
}

impl Status {
    /// 0 is the most important one.
    fn rank(self) -> u8 {
        match self {
            Self::NeedsInput(_) => 0,
            Self::Error => 1,
            Self::Working => 2,
            Self::Done => 3,
            Self::Idle => 4,
            Self::Unknown => 5,
        }
    }
}

/// The most important status and whether it is a guess, for a row that stands for several agents.
/// Of two equal ones the confirmed one wins. Leave out what is disconnected or has no data.
pub fn summary<'a>(shown: impl Iterator<Item = &'a Shown>) -> Option<(Status, bool)> {
    most_important(shown.map(|shown| (shown.status, shown.guess)))
}

/// The same of several summaries.
pub fn most_important(all: impl Iterator<Item = (Status, bool)>) -> Option<(Status, bool)> {
    all.min_by_key(|(status, guess)| (status.rank(), *guess))
}

//! Tells a person who is elsewhere that an agent waits: a notification of Windows, and the number
//! on the taskbar button. When, and about whom, is decided here without a window and without a
//! clock; `main_window/alerts.rs` carries it out, and `System` is what GPUI has not.

mod badge;
#[cfg(any(windows, test))]
mod picture;
mod system;

use std::time::{Duration, Instant};

use gpui_kit::App;
use mrx_core::Agent;

use crate::agents::waiting::{Place, Waiting};
use crate::strings;
pub use badge::Badge;
pub use system::{NoSystem, System};

/// A question has to last so long. Whoever answers at once is not disturbed.
const HELD: Duration = Duration::from_secs(6);
/// More at the same moment become one alert.
const MOST_AT_ONCE: usize = 3;

/// The name of the program for Windows. Whoever turns its notifications off does it for this name,
/// so it never changes.
const APP_ID: &str = "mRemoteX";

/// Call it before the first window: without a name GPUI shows no alert. Nothing is written.
pub fn name_program(cx: &App) {
    cx.set_app_identity(APP_ID, strings::APP_TITLE);
}

/// The questions as they are now.
pub struct Now<'a> {
    pub waiting: &'a [Waiting],
    /// These waited when their server was lost. Nobody knows what they do now.
    pub unheard: &'a [Place],
    pub is_window_active: bool,
    /// The setting.
    pub is_on: bool,
    pub now: Instant,
}

/// One question of one agent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct About {
    pub agent: Agent,
    pub place: Place,
    heard: Instant,
}

/// It has no text of the agent: that can be a command, and Windows keeps what it shows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Alert {
    pub number: u64,
    /// Never empty. The one that waits longest comes first.
    pub about: Vec<About>,
}

#[derive(PartialEq, Eq, Default, Debug)]
pub struct Decision {
    /// The numbers of alerts that are over.
    pub take_away: Vec<u64>,
    pub show: Vec<Alert>,
}

#[derive(Default)]
pub struct Alerts {
    /// What Windows shows or keeps.
    shown: Vec<Alert>,
    /// Nobody hears of a question twice.
    told: Vec<About>,
    last: u64,
}

impl About {
    fn of(waiting: &Waiting) -> Self {
        Self {
            agent: waiting.agent,
            place: waiting.place,
            heard: waiting.question.heard,
        }
    }

    pub fn is_about(&self, waiting: &Waiting) -> bool {
        *self == Self::of(waiting)
    }
}

impl Alerts {
    /// Call it after each change of the agents, of the active window and of the setting, and at
    /// `next`.
    pub fn decide(&mut self, _: &Now<'_>) -> Decision {
        Decision::default()
    }

    /// When to decide again without a change.
    pub fn next(&self, _: &Now<'_>) -> Option<Instant> {
        None
    }

    /// A person has clicked on it, and it is gone.
    pub fn clicked(&mut self, _: u64) -> Option<Alert> {
        None
    }
}

#[cfg(test)]
mod tests;

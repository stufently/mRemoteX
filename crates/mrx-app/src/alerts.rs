//! Tells a person who is elsewhere that an agent waits: a notification of Windows, and the number
//! on the taskbar button. When, and about whom, is decided here without a window and without a
//! clock; `main_window/alerts.rs` carries it out, and `System` is what GPUI has not.

mod badge;
mod button;
#[cfg(any(windows, test))]
mod icon;
#[cfg(any(windows, test))]
mod picture;
mod system;
#[cfg(windows)]
mod windows;

use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::App;
use mrx_core::Agent;

use crate::agents::waiting::{Place, Waiting};
use crate::strings;
pub use badge::Badge;
pub use button::{Outcome, Told};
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

/// Call it before the first window, which gets its taskbar button at once. `folder` has the data.
#[cfg_attr(not(windows), expect(unused_variables, reason = "no icon there"))]
pub fn begin(folder: &Path, cx: &App) -> Rc<dyn System> {
    name_program(cx);
    #[cfg(windows)]
    let system = windows::Windows::new(folder);
    #[cfg(not(windows))]
    let system = NoSystem;
    Rc::new(system)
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
    pub fn decide(&mut self, now: &Now<'_>) -> Decision {
        let unheard = |about: &About| now.unheard.contains(&about.place);
        let is_answered = |about: &About| {
            let mut waiting = now.waiting.iter();
            waiting.any(|agent| agent.is_answered && about.is_about(agent))
        };
        let goes_on = |about: &About| now.waiting.iter().any(|agent| about.is_about(agent));
        self.told.retain(|about| goes_on(about) || unheard(about));
        let mut take_away = Vec::new();
        self.shown.retain(|alert| {
            let mut about = alert.about.iter();
            let stays = about.any(|about| self.told.contains(about) && !is_answered(about));
            let stays = now.is_on && stays;
            if !stays {
                take_away.push(alert.number);
            }
            stays
        });
        let due = self
            .untold(now)
            .filter(|about| about.heard + HELD <= now.now);
        let due: Vec<_> = due.collect();
        self.told.extend(&due);
        let alerts = match due.len() {
            0 => Vec::new(),
            1..=MOST_AT_ONCE => due.into_iter().map(|about| vec![about]).collect(),
            _ => vec![due],
        };
        let show = alerts.into_iter().map(|about| {
            self.last += 1;
            let number = self.last;
            Alert { number, about }
        });
        let show: Vec<_> = show.collect();
        self.shown.extend_from_slice(&show);
        Decision { take_away, show }
    }

    /// The questions that somebody has to hear of if they last.
    fn untold(&self, now: &Now<'_>) -> impl Iterator<Item = About> {
        let calls = now.is_on && !now.is_window_active;
        let waiting = now.waiting.iter().filter(move |agent| {
            // A person who types there knows of it.
            calls && agent.question.is_new && !agent.is_answered
        });
        let waiting = waiting.map(About::of);
        waiting.filter(|about| !self.told.contains(about))
    }

    /// When to decide again without a change.
    pub fn next(&self, now: &Now<'_>) -> Option<Instant> {
        self.untold(now).map(|about| about.heard + HELD).min()
    }

    /// A person has clicked on it, and it is gone.
    pub fn clicked(&mut self, number: u64) -> Option<Alert> {
        let index = self.shown.iter().position(|alert| alert.number == number)?;
        Some(self.shown.remove(index))
    }
}

#[cfg(test)]
mod tests;

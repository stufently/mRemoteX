//! Tells a person about what they do not see: a notification of Windows, and the number on the
//! taskbar button. An agent waits or has finished, or a program in a tab says something. When, and
//! about whom, is decided here without a window and without a clock; `main_window/alerts.rs`
//! carries it out, and `System` is what GPUI has not.

pub mod asked;
mod badge;
mod button;
#[cfg(any(windows, test))]
mod icon;
mod messages;
mod news;
mod pauses;
mod permission;
#[cfg(any(windows, test))]
mod picture;
mod system;
mod untold;
#[cfg(windows)]
mod windows;

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::App;

use crate::agents::waiting::Place;
use crate::strings;
pub use badge::Badge;
pub use button::{Outcome, Told};
use messages::Messages;
pub use news::{About, Kind, News, Now, Speaker, Wanted};
use pauses::Pauses;
pub use permission::{Permission, ask_permission, permission};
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

/// It has no text of an agent or a program: only `main_window/alerts/words.rs` adds that, so that no
/// `Debug` shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Alert {
    pub number: u64,
    pub news: News,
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
    /// Nobody hears of a question or an end twice.
    told: Vec<About>,
    messages: Messages,
    /// After an end.
    pauses: Pauses<Place>,
    last: u64,
}

impl Alerts {
    /// Call it after each change of the agents, of what is on the screen, of the tabs and of the
    /// settings, after `message`, and at `next`.
    pub fn decide(&mut self, now: &Now<'_>) -> Decision {
        self.told
            .retain(|about| now.goes_on(about) || now.unheard.contains(&about.place));
        // Whoever turns it on or goes away later does not hear of an old end.
        let old = now.ends().filter(|(about, is_new)| {
            !is_new || !now.wanted.ended || now.looked_at.contains(&about.place)
        });
        let old = old.map(|(about, _)| about);
        let old: Vec<_> = old.filter(|about| !self.told.contains(about)).collect();
        self.told.extend(old);
        let mut take_away = self.take_away(now);

        let calls = self.untold(now);
        let due = calls
            .filter(|about| about.heard + HELD <= now.now)
            .collect();
        self.pauses.forget_old(now.now);
        // Whoever has finished again in the pause is told of the last end.
        let ends = self.untold_ends(now);
        let ends: Vec<_> = ends
            .filter(|about| self.pauses.end(&about.place).is_none())
            .collect();
        for about in &ends {
            self.pauses.begin(about.place, now.now);
        }
        let mut news = self.grouped(due);
        news.extend(self.grouped(ends));
        for speaker in self.messages.due(now) {
            let new = News::Message(speaker);
            self.shown.retain(|alert| {
                let stays = alert.news != new;
                if !stays {
                    take_away.push(alert.number);
                }
                stays
            });
            news.push(new);
        }
        let show = news.into_iter().map(|news| {
            self.last += 1;
            let number = self.last;
            Alert { number, news }
        });
        let show: Vec<_> = show.collect();
        self.shown.extend_from_slice(&show);
        Decision { take_away, show }
    }

    /// A program there has a message. Only the last one of a tab counts.
    pub fn message(&mut self, speaker: Speaker) {
        self.messages.arrived(speaker);
    }

    /// It can still come to an alert about the message of this tab.
    pub fn needs_message(&self, tab: u64) -> bool {
        self.messages.is_waiting(tab)
    }

    /// The alerts that nobody needs any more.
    fn take_away(&mut self, now: &Now<'_>) -> Vec<u64> {
        let mut gone = Vec::new();
        self.shown.retain_mut(|alert| {
            let stays = match &mut alert.news {
                News::Agents(about) => {
                    about.retain(|about| !now.looked_at.contains(&about.place));
                    let mut about = about.iter();
                    about.any(|about| self.told.contains(about) && now.needs(about))
                }
                News::Message(speaker) => now.may_speak(speaker),
            };
            if !stays {
                gone.push(alert.number);
            }
            stays
        });
        gone
    }

    fn grouped(&mut self, due: Vec<About>) -> Vec<News> {
        self.told.extend(&due);
        match due.len() {
            0 => Vec::new(),
            1..=MOST_AT_ONCE => {
                let each = due.into_iter().map(|about| News::Agents(vec![about]));
                each.collect()
            }
            _ => vec![News::Agents(due)],
        }
    }

    /// A person has clicked on it, and it is gone.
    pub fn clicked(&mut self, number: u64) -> Option<Alert> {
        let index = self.shown.iter().position(|alert| alert.number == number)?;
        Some(self.shown.remove(index))
    }
}

#[cfg(test)]
mod tests;

//! The questions of some agents, by the second.

use super::*;
use crate::agents::question::Question;

pub const SECOND: Duration = Duration::from_secs(1);

/// The questions of some agents, and a window that is not in use.
pub struct Agents {
    pub start: Instant,
    pub waiting: Vec<Waiting>,
    pub unheard: Vec<Place>,
    pub is_window_active: bool,
    pub is_on: bool,
    pub alerts: Alerts,
}

impl Agents {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            waiting: Vec::new(),
            unheard: Vec::new(),
            is_window_active: false,
            is_on: true,
            alerts: Alerts::default(),
        }
    }

    /// The agent in this tab asks something at this second.
    pub fn asks(&mut self, tab: u64, second: u32) -> &mut Waiting {
        self.is_over(tab);
        let heard = self.start + SECOND * second;
        self.waiting.push(Waiting {
            agent: Agent::Claude,
            place: Place::Tab(tab),
            is_answered: false,
            question: Question {
                since: heard,
                heard,
                is_new: true,
            },
            before: Duration::ZERO,
        });
        self.waiting.last_mut().unwrap()
    }

    pub fn is_over(&mut self, tab: u64) {
        self.waiting.retain(|agent| agent.place != Place::Tab(tab));
    }

    pub fn at<R>(&mut self, second: f32, ask: impl FnOnce(&mut Alerts, &Now<'_>) -> R) -> R {
        let now = Now {
            waiting: &self.waiting,
            unheard: &self.unheard,
            is_window_active: self.is_window_active,
            is_on: self.is_on,
            now: self.start + SECOND.mul_f32(second),
        };
        ask(&mut self.alerts, &now)
    }

    /// The tabs of each new alert.
    pub fn shown(&mut self, second: f32) -> Vec<Vec<u64>> {
        let decision = self.at(second, Alerts::decide);
        assert!(decision.take_away.is_empty(), "{decision:?}");
        decision.show.iter().map(tabs).collect()
    }

    /// The numbers of the alerts that go, and nothing new comes.
    pub fn gone(&mut self, second: f32) -> Vec<u64> {
        let decision = self.at(second, Alerts::decide);
        assert!(decision.show.is_empty(), "{decision:?}");
        decision.take_away
    }
}

pub fn tabs(alert: &Alert) -> Vec<u64> {
    let tabs = alert.about.iter().map(|about| match about.place {
        Place::Tab(tab) => tab,
        Place::Pane(_) => panic!("no tab"),
    });
    tabs.collect()
}

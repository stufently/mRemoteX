//! What some agents do and some programs say, by the second.

use std::time::Instant;

use mrx_core::Agent;

use super::*;
use crate::agents::ended::{End, Ended};
use crate::agents::question::Question;
use crate::agents::waiting::{Place, Waiting};

pub const SECOND: Duration = Duration::from_secs(1);
pub const ALL: Wanted = Wanted {
    waiting: true,
    ended: true,
    messages: true,
};
pub const NONE: Wanted = Wanted {
    waiting: false,
    ended: false,
    messages: false,
};

/// Each in a tab of its own, and nobody looks at one.
pub struct Agents {
    pub start: Instant,
    pub waiting: Vec<Waiting>,
    pub ended: Vec<Ended>,
    pub unheard: Vec<Place>,
    pub looked_at: Vec<Place>,
    pub speaking: Vec<Speaker>,
    pub wanted: Wanted,
    pub alerts: Alerts,
}

impl Agents {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            waiting: Vec::new(),
            ended: Vec::new(),
            unheard: Vec::new(),
            looked_at: Vec::new(),
            speaking: Vec::new(),
            wanted: ALL,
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
            },
            before: Duration::ZERO,
        });
        self.waiting.last_mut().unwrap()
    }

    /// It has finished at this second.
    pub fn ends(&mut self, tab: u64, second: u32) -> &mut End {
        self.is_over(tab);
        self.ended.push(Ended {
            agent: Agent::Claude,
            place: Place::Tab(tab),
            end: End {
                has_failed: false,
                heard: self.start + SECOND * second,
                is_new: true,
            },
        });
        &mut self.ended.last_mut().unwrap().end
    }

    /// The agent works, or there is none.
    pub fn is_over(&mut self, tab: u64) {
        self.waiting.retain(|agent| agent.place != Place::Tab(tab));
        self.ended.retain(|agent| agent.place != Place::Tab(tab));
    }

    pub fn look_at(&mut self, tab: u64) {
        self.looked_at = vec![Place::Tab(tab)];
    }

    pub fn at<R>(&mut self, second: f32, ask: impl FnOnce(&mut Alerts, &Now<'_>) -> R) -> R {
        let now = Now {
            waiting: &self.waiting,
            ended: &self.ended,
            unheard: &self.unheard,
            looked_at: &self.looked_at,
            speaking: &self.speaking,
            wanted: self.wanted,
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

/// A program in this tab.
pub fn program(tab: u64) -> Speaker {
    Speaker {
        tab,
        attempt: 1,
        session: None,
    }
}

pub fn tabs(alert: &Alert) -> Vec<u64> {
    let about = match &alert.news {
        News::Agents(about) => about,
        News::Message(speaker) => return vec![speaker.tab],
    };
    let tabs = about.iter().map(|about| match about.place {
        Place::Tab(tab) => tab,
        Place::Pane(_) => panic!("no tab"),
    });
    tabs.collect()
}

//! One agent, in a pane of tmux or in a tab.

use std::collections::btree_map;
use std::time::{Duration, Instant};

use mrx_agent::{Pane, Raw, Shown, Source, Stamp, Status};
use mrx_core::Agent;

use super::ended::{self, End, Stamped};
use super::question::{Before, Question, Stamps};

pub struct Entry {
    pub agent: Agent,
    pane: Pane,
    /// The stamp of the last report, if that was an end.
    end: Option<Stamp>,
    /// When a tab told of its end first, by the clock of this computer and since 1970: such a report
    /// has no stamp.
    told: Option<Duration>,
    /// When it was found.
    found: Instant,
    /// How long it had already waited for a person then, by the clock of the server.
    waited: Duration,
    typed: Option<Instant>,
    /// The stamp of the last report. Outer None: there was no report yet.
    stamp: Option<Option<Stamp>>,
    /// What it said.
    text: Option<String>,
    question: Option<Question>,
    source: Option<Source>,
    /// The turn that is over.
    over: Option<Stamped>,
}

/// What is drawn of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sign {
    pub shown: Shown,
    /// The agent itself says what it does, also if `shown` is a guess. For the alerts.
    pub is_known: bool,
    /// When it was done, since 1970: by the clock of the server, for a tab without tmux by ours.
    pub ended: Option<Duration>,
}

impl Entry {
    fn new(agent: Agent, now: Instant) -> Self {
        Self {
            agent,
            pane: Pane::new(agent),
            end: None,
            told: None,
            found: now,
            waited: Duration::ZERO,
            typed: None,
            stamp: None,
            text: None,
            question: None,
            source: None,
            over: None,
        }
    }

    /// Another agent in the same place begins anew.
    pub fn of<K: Ord>(
        place: btree_map::Entry<'_, K, Self>,
        agent: Agent,
        now: Instant,
    ) -> &mut Self {
        let entry = place.or_insert_with(|| Self::new(agent, now));
        if entry.agent != agent {
            *entry = Self::new(agent, now);
        }
        entry
    }

    /// `server_now`: seconds, 0 if nobody knows. For a tab without tmux the time of this computer.
    pub fn update(&mut self, raw: Option<Raw>, server_now: u64, before: Before, now: Instant) {
        self.source = raw.as_ref().map(|raw| raw.source);
        let stamp = raw.as_ref().and_then(|raw| raw.stamp.clone());
        let is_end = raw.as_ref().is_some_and(|raw| raw.status == Status::Done);
        if self.found == now
            && let Some(stamp) = &stamp
        {
            let server_now = Duration::from_secs(server_now);
            self.waited = server_now.saturating_sub(since_1970(stamp));
        }
        let last = self.stamp.replace(stamp.clone());
        let is_known = last.is_some();
        let text = raw.as_ref().and_then(|raw| raw.message.clone());
        let stamps = Stamps {
            now: stamp.clone(),
            last: last.flatten(),
            has_same_text: text.is_some() && text == self.text,
        };
        self.text = text;
        let over = self.over.take();
        self.over = ended::next(over, raw.as_ref(), &stamps, (before, is_known), now);
        // The same end can be told again.
        let told = raw
            .as_ref()
            .filter(|raw| is_end && raw.source == Source::Tab);
        self.told = told.map(|_| self.told.unwrap_or(Duration::from_secs(server_now)));
        self.end = stamp.filter(|_| is_end);
        self.pane.update(raw, server_now, now);
        self.question = self.pane.waiting_since().map(|since| {
            let last = self.question.filter(|last| last.since == since);
            Question::next(last, since, now, before, &stamps)
        });
    }

    pub fn end(&self) -> Option<&Stamp> {
        self.end.as_ref()
    }

    /// A person sees it. Gives the end that nobody had seen.
    pub fn look(&mut self) -> Option<Stamp> {
        self.pane.looked_at()
    }

    /// A person has typed something into its terminal.
    pub fn typed(&mut self, now: Instant) {
        self.typed = Some(now);
        self.pane.typed(now);
    }

    /// Somebody has typed since the question. Only tmux 3.9 goes on to say that the agent waits.
    pub fn is_answered(&self) -> bool {
        let question = self.waits().map(|(question, _)| question.heard);
        question.is_some() && self.typed >= question
    }

    pub fn sign(&self, now: Instant) -> Option<Sign> {
        let shown = self.pane.shown(now)?;
        // Idle: somebody has seen the end.
        let is_over = matches!(shown.status, Status::Done | Status::Idle);
        Some(Sign {
            ended: self
                .end
                .as_ref()
                .map(since_1970)
                .or(self.told)
                .filter(|_| is_over),
            is_known: self.pane.is_known(now),
            shown,
        })
    }

    /// Whether tmux can have passed it on to the terminal around it. Only 3.9 does, and it gives the
    /// state to the poll, too. Of OpenCode the poll takes the hook there all the same.
    pub fn is_passed_on(&self) -> bool {
        self.source == Some(Source::Tmux) || self.agent == Agent::OpenCode
    }

    /// Nobody has seen it, and its pause is over: the agent can go on until then.
    pub fn ended(&self, now: Instant) -> Option<End> {
        let (end, _) = self.over.as_ref()?;
        let expected = match end.has_failed {
            true => Status::Error,
            false => Status::Done,
        };
        let is_in_pause = self.next_change().is_some_and(|then| now < then);
        let is_over = self.pane.shown(now)?.status == expected;
        (is_over && !is_in_pause).then_some(*end)
    }

    /// What the agent has written about the state that is shown.
    pub fn message(&self, now: Instant) -> Option<String> {
        self.pane.shown(now)?.message
    }

    /// A person may have heard of it.
    pub fn is_news(&self) -> bool {
        self.over.is_some() || self.waits().is_some()
    }

    pub fn next_change(&self) -> Option<Instant> {
        self.pane.next_change()
    }

    /// What it surely asks a person, and how long it had waited before this program knew.
    pub fn waits(&self) -> Option<(Question, Duration)> {
        let since = self.pane.waiting_since()?;
        let before = match since == self.found {
            true => self.waited,
            false => Duration::ZERO,
        };
        Some((self.question?, before))
    }
}

pub fn since_1970(stamp: &Stamp) -> Duration {
    // 19 digits fit.
    Duration::from_nanos(stamp.as_str().parse().unwrap_or_default())
}

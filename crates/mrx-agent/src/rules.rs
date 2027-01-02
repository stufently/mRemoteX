//! What is shown of the reports of one agent, and when it changes.

mod event;

use std::time::Instant;

use mrx_core::Agent;

use crate::{Raw, Shown, Source, Stamp, Status};
use event::{Age, Event, MAYBE_WORKING, View, pause};

/// Characters.
const MAX_MESSAGE: usize = 300;

/// One agent in a pane of tmux or in a tab. Make a new one for another agent, and drop it when
/// there is no agent any more.
pub struct Pane {
    agent: Agent,
    /// Stays without a report, too: the same one can come again, and it is still answered or seen.
    event: Option<Event>,
    /// The last update had a report.
    reported: bool,
    /// Shown during the pause of the event.
    before: View,
    updated: Option<Instant>,
    typed: Option<Instant>,
    waiting: Option<Instant>,
}

impl Pane {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            event: None,
            reported: false,
            before: MAYBE_WORKING,
            updated: None,
            typed: None,
            waiting: None,
        }
    }

    /// After each poll, with what it has found. For a tab only when the agent has reported
    /// something: there each call is a sign of life. None: the agent is there, but says nothing.
    /// `server_now` is the clock of the server in seconds since 1970; it counts only with a stamp.
    ///
    /// If `Seen` has the stamp of an end, call `looked_at` next.
    pub fn update(&mut self, raw: Option<Raw>, server_now: u64, now: Instant) {
        let shown = self.view(now);
        let last = self.updated.replace(now);
        self.reported = raw.is_some();
        let Some(mut raw) = raw else {
            self.waiting = None;
            // Without a stamp nobody can tell whether the next one is the same.
            self.event.take_if(|event| event.raw.stamp.is_none());
            return;
        };
        raw.message = raw.message.map(cut);
        match &mut self.event {
            Some(event) if event.is_same(&raw) => {
                event.raw = raw;
                event.pause_end.take_if(|end| *end <= now);
            }
            _ => {
                self.before = match shown {
                    None | Some((Status::Unknown, _)) => MAYBE_WORKING,
                    Some(view) => view,
                };
                let since_poll = last.map(|last| now.saturating_duration_since(last));
                let age = Age::new(&raw, server_now, since_poll);
                self.event = Some(self.new_event(raw, &age, now));
            }
        }
        let waits = self.event.as_ref().is_some_and(Event::waits);
        self.waiting = waits.then(|| self.waiting.unwrap_or(now));
    }

    fn new_event(&self, raw: Raw, age: &Age, now: Instant) -> Event {
        let rest = pause(self.agent, &raw).saturating_sub(age.get());
        // The answer can come before the poll that brings the question.
        let answered = self.typed.filter(|typed| {
            raw.source == Source::Hook && age.is_surely_over(now.saturating_duration_since(*typed))
        });
        // The same end, told again.
        let seen = raw.source == Source::Tab
            && raw.status == Status::Done
            && self.event.as_ref().is_some_and(|event| event.seen);
        Event {
            raw,
            came: now,
            pause_end: (!rest.is_zero()).then(|| now + rest),
            answered,
            seen,
        }
    }

    /// A person has typed something into this pane through this program.
    pub fn typed(&mut self, now: Instant) {
        self.typed = Some(now);
        let Some(event) = &mut self.event else {
            return;
        };
        // tmux itself tells the next state soon enough.
        if event.raw.source == Source::Tmux {
            return;
        }
        event.answered.get_or_insert(now);
        if matches!(self.before.0, Status::NeedsInput(_)) {
            self.before = MAYBE_WORKING;
        }
        self.waiting = None;
    }

    /// The pane is on the screen of the window in use. Returns what to remember in `Seen`: the
    /// stamp of an end that nobody had seen.
    pub fn looked_at(&mut self) -> Option<Stamp> {
        if self.before.0 == Status::Done {
            self.before = (Status::Idle, false);
        }
        let event = self.event.as_mut().filter(|_| self.reported)?;
        if event.raw.status != Status::Done || event.seen {
            return None;
        }
        event.seen = true;
        event.raw.stamp.clone()
    }

    /// None: before the first update. A question is sure only while `waiting_since` says so: what is
    /// shown and what is counted are the same.
    pub fn shown(&self, now: Instant) -> Option<Shown> {
        let (status, guess) = self.view(now)?;
        let guess = guess || matches!(status, Status::NeedsInput(_)) && self.waiting.is_none();
        let event = self.event.as_ref().filter(|_| self.reported);
        // It belongs to the state it came with.
        let message = event
            .filter(|event| !is_in(event.pause_end, now) && event.raw.status == status)
            .and_then(|event| event.raw.message.clone());
        Some(Shown {
            agent: self.agent,
            status,
            guess,
            message,
        })
    }

    fn view(&self, now: Instant) -> Option<View> {
        self.updated?;
        let event = self.event.as_ref().filter(|_| self.reported);
        Some(match event {
            None => (Status::Unknown, false),
            Some(event) if is_in(event.pause_end, now) => self.before,
            Some(event) => event.view(now),
        })
    }

    /// Whether the agent surely says what it does, by its last report. `shown` can still be a guess:
    /// a pause goes on, or a person has answered and the next hook is not there yet.
    pub fn is_known(&self, now: Instant) -> bool {
        let event = self.event.as_ref().filter(|_| self.reported);
        event.is_some_and(|event| {
            let (status, guess) = match event.raw.source {
                // Its silence can mean that it is gone.
                Source::Tab => event.view(now),
                Source::Hook | Source::Tmux => (event.raw.status, event.raw.maybe),
            };
            !guess && status != Status::Unknown
        })
    }

    /// Since when the agent surely waits for a person. It is the time of the first poll that has
    /// brought it, and it ends with input or another report, even if that has a pause.
    pub fn waiting_since(&self) -> Option<Instant> {
        self.waiting
    }

    /// When to look at `shown` again without an update. It can be in the past: then it is over.
    pub fn next_change(&self) -> Option<Instant> {
        self.event.as_ref().filter(|_| self.reported)?.next_change()
    }
}

/// Whether the pause goes on.
fn is_in(pause_end: Option<Instant>, now: Instant) -> bool {
    pause_end.is_some_and(|end| now < end)
}

fn cut(mut message: String) -> String {
    if let Some((end, _)) = message.char_indices().nth(MAX_MESSAGE) {
        message.truncate(end);
    }
    message
}

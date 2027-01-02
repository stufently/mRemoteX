//! What the agent in a terminal says about itself, and the last message of a program there, for every
//! tab: an agent in the background is the one that somebody waits for.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use mrx_agent::program::Records;
use mrx_agent::{Raw, Status};
use mrx_core::Agent;
use mrx_term::{Message, ProgramEvent};
use parking_lot::Mutex;
use tokio::sync::Notify;

/// The window looks once in this time at most: a program that reports all the time must not keep
/// it busy. The first report comes at once.
pub const REPORT_PAUSE: Duration = Duration::from_millis(100);

/// The session writes to it on its thread, and the window waits for `news`.
#[derive(Default)]
pub struct AgentReports {
    records: Mutex<Records>,
    /// There is a report since the last `has_report`.
    has_report: AtomicBool,
    message: Mutex<Option<Message>>,
    /// How many questions the agent has asked.
    questions: AtomicU64,
    /// Several at once count as one.
    news: Notify,
}

impl AgentReports {
    /// From the thread of the session.
    pub(super) fn add(&self, events: Vec<ProgramEvent>) {
        if events.is_empty() {
            return;
        }
        let mut records = self.records.lock();
        let mut counts = false;
        for event in events {
            let last = records.raw();
            counts |= records.apply(event);
            let now = records.raw();
            // The same report once more is the same question.
            if asks(now.as_ref()) && now != last {
                self.questions.fetch_add(1, Ordering::Relaxed);
            }
        }
        if counts {
            self.has_report.store(true, Ordering::Release);
            self.news.notify_one();
        }
    }

    /// From the thread of the session. A newer message takes the place of the last one.
    pub(super) fn add_message(&self, message: Message) {
        *self.message.lock() = Some(message);
        self.news.notify_one();
    }

    pub fn take_message(&self) -> Option<Message> {
        self.message.lock().take()
    }

    /// The session is over, and its programs with it.
    pub fn clear(&self) {
        if self.records.lock().clear() {
            self.has_report.store(true, Ordering::Release);
            self.news.notify_one();
        }
    }

    /// Until the agent has said something since the last call, even if it is the same, or is gone.
    /// Or until there is a message.
    pub async fn news(&self) {
        self.news.notified().await;
    }

    /// Whether the agent has said something since the last call, or is gone. The same report once more
    /// would mean that it has: a question that is answered would be a new one.
    pub fn has_report(&self) -> bool {
        self.has_report.swap(false, Ordering::Acquire)
    }

    /// Which question this agent waits with. None: it does not say that it waits. Only under the lock of
    /// the terminal it is surely the one on the screen.
    pub fn question(&self, agent: Agent) -> Option<u64> {
        let raw = self.records.lock().raw();
        let is_its = raw.as_ref().is_some_and(|(other, _)| *other == agent);
        (is_its && asks(raw.as_ref())).then(|| self.questions.load(Ordering::Relaxed))
    }

    /// The last report. None: there is no agent.
    pub fn raw(&self) -> Option<(Agent, Raw)> {
        self.records.lock().raw()
    }
}

fn asks(report: Option<&(Agent, Raw)>) -> bool {
    report.is_some_and(|(_, raw)| matches!(raw.status, Status::NeedsInput(_)) && !raw.maybe)
}

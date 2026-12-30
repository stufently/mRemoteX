//! What the agent in a terminal says about itself, for every tab: an agent in the background is the
//! one that somebody waits for.

use std::time::Duration;

use mrx_agent::Raw;
use mrx_agent::program::Records;
use mrx_core::Agent;
use mrx_term::ProgramEvent;
use parking_lot::Mutex;
use tokio::sync::Notify;

/// The window looks once in this time at most: a program that reports all the time must not keep
/// it busy. The first report comes at once.
pub const REPORT_PAUSE: Duration = Duration::from_millis(100);

/// The session writes to it on its thread, and the window waits for `news`.
#[derive(Default)]
pub struct AgentReports {
    records: Mutex<Records>,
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
            counts |= records.apply(event);
        }
        if counts {
            self.news.notify_one();
        }
    }

    /// The session is over, and its programs with it.
    pub fn clear(&self) {
        if self.records.lock().clear() {
            self.news.notify_one();
        }
    }

    /// Until the agent has said something since the last call, even if it is the same, or is gone.
    pub async fn news(&self) {
        self.news.notified().await;
    }

    /// The last report. None: there is no agent.
    pub fn raw(&self) -> Option<(Agent, Raw)> {
        self.records.lock().raw()
    }
}

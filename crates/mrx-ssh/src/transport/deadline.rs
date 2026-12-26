//! The time limit of the current phase.

use std::time::Duration;

use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

/// When the current phase of the connection must be over. There is no limit
/// while a human decides about a host key.
#[derive(Clone)]
pub(crate) struct Deadline(watch::Sender<Option<Instant>>);

impl Deadline {
    pub(crate) fn none() -> Self {
        Self(watch::Sender::new(None))
    }

    pub(crate) fn set(&self, limit: Duration) {
        self.0.send_replace(Instant::now().checked_add(limit));
    }

    pub(crate) fn clear(&self) {
        self.0.send_replace(None);
    }

    pub(crate) async fn passed(&self) {
        let mut deadline = self.0.subscribe();
        loop {
            let at = *deadline.borrow_and_update();
            let sleep = async {
                match at {
                    Some(at) => sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                // Never an error: self holds a sender.
                _ = deadline.changed() => {}
                () = sleep => return,
            }
        }
    }
}

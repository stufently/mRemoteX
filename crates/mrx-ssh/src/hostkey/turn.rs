//! Changes of the list from async code.

use std::sync::Arc;
use std::time::Duration;

use tokio::task::spawn_blocking;
use tokio::time::timeout;

use super::{HostKeyError, HostKeyStore};

impl HostKeyStore {
    /// Runs `trust` or `replace` on a thread for blocking calls. The changes take turns
    /// before they get a thread, so a dead disk holds one thread and not one for each tab.
    ///
    /// Nothing can stop a thread that waits for a dead disk. After the time limit it goes on
    /// alone and keeps its turn, and the key is trusted if it succeeds.
    pub async fn in_turn(
        self: Arc<Self>,
        limit: Duration,
        change: impl FnOnce(&Self) -> Result<(), HostKeyError> + Send + 'static,
    ) -> Result<(), HostKeyError> {
        let changing = async {
            // Never an error: nobody closes the semaphore.
            let turn = self.saving.clone().acquire_owned().await;
            let work = move || {
                let _turn = turn;
                change(&self)
            };
            spawn_blocking(work).await
        };
        match timeout(limit, changing).await {
            Ok(Ok(result)) => result,
            // Never the text of a panic: it may hold data.
            Ok(Err(_)) => Err(HostKeyError::Internal),
            Err(_) => Err(HostKeyError::NoAnswer),
        }
    }
}

//! The trusted keys of servers: the host key store saves them, not the window.

use mrx_core::HostRecord;
use mrx_ssh::{KnownHostsFile, SaveKeysError};
use mrx_store::Part;

use super::{News, NotSaved, Saver};
use crate::strings;

/// Waits for the disk, so not for the thread of the window or of a runtime.
impl KnownHostsFile for Saver {
    fn save(&self, records: &[HostRecord]) -> Result<(), SaveKeysError> {
        let part = Part::KnownHosts(records.to_vec());
        let broke = |_| Err(NotSaved::Failed(strings::SAVING_BROKE.into()));
        let saved = Saver::save(self, part)
            .blocking_recv()
            .unwrap_or_else(broke);
        // The tab only gets a text. The window can offer a way on.
        let _ = self.news.send(News::Keys(saved.clone()));
        saved.map_err(|reason| match reason {
            NotSaved::Outside { .. } => SaveKeysError::ChangedOutside,
            reason => SaveKeysError::Failed(strings::why_not_saved(&reason)),
        })
    }
}

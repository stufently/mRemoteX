//! `settings.json` and `session.json` on the thread that has the lock of the folder.

use std::sync::atomic::Ordering;

use mrx_core::SessionState;
use mrx_store::{Settings, Warning, load_settings, save_settings};
use tokio::sync::oneshot;

use super::folder::{Folder, Held};
use super::{Job, Saver};

/// The settings, and why they are not those of the file.
pub type Loaded = (Settings, Option<Warning>);

impl Saver {
    /// Does not count as a change of the document: nobody waits for it or asks about it.
    pub fn save_settings(&self, settings: Settings) -> oneshot::Receiver<Result<(), String>> {
        self.flags.settings.store(true, Ordering::SeqCst);
        self.send(|answer| Job::Settings(settings, answer))
    }
}

impl Saver {
    /// What the next start opens again. It does not count as a change of the document either.
    pub fn save_session(&self, session: SessionState) -> oneshot::Receiver<bool> {
        self.flags.settings.store(true, Ordering::SeqCst);
        self.send(|answer| Job::Session(session, answer))
    }
}

impl Folder {
    /// Only reads, so it needs no lock.
    pub(super) fn settings(&self) -> Loaded {
        load_settings(&self.path)
    }

    /// None: the folder is not ours.
    pub(super) fn save_settings(&self, settings: &Settings) -> Option<Result<(), String>> {
        if matches!(self.held, Held::Nothing) {
            return None;
        }
        let saved = save_settings(&self.path, settings);
        Some(saved.map_err(|error| error.to_string()))
    }
}

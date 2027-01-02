//! The end of the thread, for the end of the program.

use std::convert::Infallible;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use super::{Job, NotSaved, Saver};
use crate::strings;

/// The place of the window and its tabs are not worth a longer wait.
const SETTINGS_LIMIT: Duration = Duration::from_secs(2);

pub struct SaverEnd {
    saver: Saver,
    ended: Receiver<Infallible>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum End {
    Done,
    /// The folder is free, and the user wants the program again.
    Restart,
    /// The disk still works after the time limit.
    TooSlow,
    /// The last changes of the document are lost.
    Failed(NotSaved),
}

/// The saves of the tree. Nobody but the end of the program can tell about the last one when
/// the window is gone.
#[derive(Default)]
pub(super) struct Document {
    pub(super) sent: usize,
    pub(super) done: usize,
    /// Why the last one has failed.
    pub(super) failed: Option<NotSaved>,
}

impl SaverEnd {
    pub(super) fn new(saver: Saver, ended: Receiver<Infallible>) -> Self {
        Self { saver, ended }
    }

    /// Lets the thread do what it was given so far and end. A program that has saved nothing
    /// does not wait for a dead disk, nor does one whose user has agreed to lose the rest.
    pub fn finish(&self, limit: Duration) -> End {
        let _ = self.saver.jobs.send(Job::End);
        let is_set = |flag: &std::sync::atomic::AtomicBool| flag.load(Ordering::SeqCst);
        let flags = &self.saver.flags;
        let restart = is_set(&flags.restart);
        // The next program needs the folder, so a restart always waits.
        if !restart && (is_set(&flags.abandoned) || !is_set(&flags.used)) {
            if is_set(&flags.settings) && !is_set(&flags.abandoned) {
                let _ = self.ended.recv_timeout(limit.min(SETTINGS_LIMIT));
            }
            return End::Done;
        }
        match self.ended.recv_timeout(limit) {
            Err(RecvTimeoutError::Timeout) => End::TooSlow,
            _ if restart => End::Restart,
            _ => self.unsaved().map_or(End::Done, End::Failed),
        }
    }

    /// For a test that reads the files after the end: `finish` leaves the settings and the tabs to a
    /// slow disk.
    #[cfg(test)]
    pub fn finish_all(&self, limit: Duration) -> End {
        let end = self.finish(limit);
        let ended = self.ended.recv_timeout(limit);
        assert_eq!(ended, Err(RecvTimeoutError::Disconnected));
        end
    }

    /// After the end of the thread.
    fn unsaved(&self) -> Option<NotSaved> {
        let document = self.saver.flags.document();
        match document.done < document.sent {
            true => Some(NotSaved::Failed(strings::SAVING_BROKE.into())),
            false => document.failed.clone(),
        }
    }
}

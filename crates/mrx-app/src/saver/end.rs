//! The end of the thread, for the end of the program.

use std::convert::Infallible;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use super::{Job, Saver};

pub struct SaverEnd {
    saver: Saver,
    ended: Receiver<Infallible>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Done,
    /// The folder is free, and the user wants the program again.
    Restart,
    /// The disk still works after the time limit.
    TooSlow,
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
            return End::Done;
        }
        match self.ended.recv_timeout(limit) {
            Err(RecvTimeoutError::Timeout) => End::TooSlow,
            _ if restart => End::Restart,
            _ => End::Done,
        }
    }
}

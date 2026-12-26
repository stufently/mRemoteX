//! Saves the data of the user on one thread, which owns the store. Nobody else waits for
//! the disk, and the jobs are done in the order in which they came.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use std::{io, thread};

use mrx_core::{Document, HostRecord};
use mrx_ssh::{KnownHostsFile, SaveKeysError};
use mrx_store::{OpenError, Opened, Part, Problem, Store, StoreError, Warning};
use tokio::sync::oneshot;

use crate::strings;

type Saved = Result<Vec<Warning>, StoreError>;

enum Job {
    Save(Part, oneshot::Sender<Saved>),
    End,
}

#[derive(Clone)]
pub struct Saver {
    jobs: Sender<Job>,
    /// Something was to be saved, so the end of the program has to wait.
    used: Arc<AtomicBool>,
}

/// Why nothing can be read or saved. The folder is free again and as it was.
pub enum NotReady {
    Error(OpenError),
    MasterPassword,
    Problem(Problem),
}

/// Gets an error if the thread has died.
pub type Opening = oneshot::Receiver<Result<Document, NotReady>>;

impl Saver {
    /// Starts the thread, which opens the store first. Jobs can come before that. They
    /// fail if there is no store in the end.
    pub fn start(
        open: impl FnOnce() -> Result<Opened, OpenError> + Send + 'static,
    ) -> io::Result<(Self, Opening, SaverEnd)> {
        let (jobs, waiting) = channel();
        let (opened, opening) = oneshot::channel();
        let (running, ended) = channel();
        let run = move || {
            // Dropped last, also after a panic.
            let _running: Sender<Infallible> = running;
            let not_ready = match open() {
                Ok(Opened::Ready(store, document, _)) => {
                    let _ = opened.send(Ok(document));
                    return work(store, &waiting);
                }
                Ok(Opened::Locked(_)) => NotReady::MasterPassword,
                Ok(Opened::Problem(recovery)) => NotReady::Problem(*recovery.problem()),
                Err(error) => NotReady::Error(error),
            };
            let _ = opened.send(Err(not_ready));
        };
        thread::Builder::new().name("saver".into()).spawn(run)?;
        let saver = Self {
            jobs,
            used: Arc::default(),
        };
        let end = SaverEnd {
            saver: saver.clone(),
            ended,
        };
        Ok((saver, opening, end))
    }

    /// The receiver gets an error if the thread has ended: then nothing was saved, or
    /// nobody knows.
    pub fn save(&self, part: Part) -> oneshot::Receiver<Saved> {
        let (answer, saved) = oneshot::channel();
        self.used.store(true, Ordering::SeqCst);
        // Without the thread the job is dropped here, and the answer with it.
        let _ = self.jobs.send(Job::Save(part, answer));
        saved
    }
}

fn work(_store: Box<Store>, jobs: &Receiver<Job>) {
    while let Ok(Job::Save(part, answer)) = jobs.recv() {
        // Not written yet.
        drop((part, answer));
    }
}

/// Waits for the disk, so not for the thread of the window or of a runtime.
impl KnownHostsFile for Saver {
    fn save(&self, records: &[HostRecord]) -> Result<(), SaveKeysError> {
        let part = Part::KnownHosts(records.to_vec());
        match Saver::save(self, part).blocking_recv() {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(StoreError::ChangedOutside(_))) => Err(SaveKeysError::ChangedOutside),
            Ok(Err(error)) => Err(SaveKeysError::Failed(error.to_string())),
            Err(_) => Err(SaveKeysError::Failed(strings::SAVING_BROKE.into())),
        }
    }
}

/// The end of the thread, for the end of the program.
pub struct SaverEnd {
    saver: Saver,
    ended: Receiver<Infallible>,
}

impl SaverEnd {
    /// Lets the thread do what it was given so far and end. `false` if it still works after
    /// the time limit. A program that has saved nothing does not wait for a dead disk.
    pub fn finish(&self, limit: Duration) -> bool {
        let _ = self.saver.jobs.send(Job::End);
        if !self.saver.used.load(Ordering::SeqCst) {
            return true;
        }
        let ended = self.ended.recv_timeout(limit);
        matches!(ended, Err(RecvTimeoutError::Disconnected))
    }
}

#[cfg(test)]
mod tests;

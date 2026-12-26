//! Reads and saves the data of the user on one thread, which owns the folder: the store, and
//! before that a locked or damaged one. Nobody else waits for the disk or the master password,
//! and the jobs are done in the order in which they came.

mod end;
mod folder;
mod found;
mod keys;
mod saving;
mod start_over;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{io, thread};

use mrx_store::{DataFile, Part, Warning};
use tokio::sync::{mpsc, oneshot};

use end::Document;

pub use end::{End, SaverEnd};
pub use folder::Folder;
pub use found::{Answer, FileInfo, Found, Open, Step};

/// Why a save was refused. The changes are only in memory.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotSaved {
    /// Another program has changed the file. `only_copy`: there is no such file, but this copy
    /// of it, which this program has not written.
    Outside {
        file: DataFile,
        only_copy: Option<String>,
    },
    /// Nothing can be saved until the program is started again.
    RestartNeeded,
    /// The passwords of another account are in the way.
    SecretsUnreadable,
    /// Trying again can help.
    Failed(String),
}

pub type Saved = Result<(), NotSaved>;

/// What the window has to know without having asked.
pub enum News {
    /// Of any save.
    Warnings(Vec<Warning>),
    /// The host key store has tried to save the keys of servers.
    Keys(Saved),
}

enum Job {
    Save(Part, oneshot::Sender<Saved>),
    KeepMine(DataFile, oneshot::Sender<Saved>),
    NewSecrets(oneshot::Sender<Saved>),
    Answer(Answer, oneshot::Sender<Step>),
    End,
}

#[derive(Default)]
struct Flags {
    /// Something was to be saved, so the end of the program has to wait.
    used: AtomicBool,
    /// The user has agreed to lose what is not saved yet.
    abandoned: AtomicBool,
    /// The program starts again after its end.
    restart: AtomicBool,
    document: Mutex<Document>,
}

impl Flags {
    fn document(&self) -> MutexGuard<'_, Document> {
        self.document.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone)]
pub struct Saver {
    jobs: Sender<Job>,
    news: mpsc::UnboundedSender<News>,
    flags: Arc<Flags>,
}

/// What the start of the thread gives.
pub struct Started {
    pub saver: Saver,
    /// What is in the folder. An error: the thread has died.
    pub first: oneshot::Receiver<Step>,
    pub news: mpsc::UnboundedReceiver<News>,
    pub end: SaverEnd,
}

impl Saver {
    /// Starts the thread, which opens the folder first, and again when a person wants it.
    pub fn start(folder: Folder) -> io::Result<Started> {
        let (jobs, waiting) = channel();
        let (opened, first) = oneshot::channel();
        let (running, ended) = channel();
        let (news, new) = mpsc::unbounded_channel();
        let reporter = news.clone();
        let flags = Arc::<Flags>::default();
        let of_thread = flags.clone();
        let run = move || {
            // Dropped last, also after a panic: the folder is free by then.
            let _running: Sender<std::convert::Infallible> = running;
            let mut folder = folder;
            let _ = opened.send(folder.open());
            work(&mut folder, &waiting, &reporter, &of_thread);
        };
        thread::Builder::new().name("saver".into()).spawn(run)?;
        let saver = Self { jobs, news, flags };
        Ok(Started {
            end: SaverEnd::new(saver.clone(), ended),
            saver,
            first,
            news: new,
        })
    }

    /// The receiver gets an error if the thread has ended: then nothing was saved, or
    /// nobody knows.
    pub fn save(&self, part: Part) -> oneshot::Receiver<Saved> {
        self.flags.used.store(true, Ordering::SeqCst);
        if let Part::Connections { .. } = part {
            self.flags.document().sent += 1;
        }
        self.send(|answer| Job::Save(part, answer))
    }

    /// Puts the version of this program back in the place of a changed file.
    pub fn keep_mine(&self, file: DataFile) -> oneshot::Receiver<Saved> {
        self.flags.used.store(true, Ordering::SeqCst);
        self.send(|answer| Job::KeepMine(file, answer))
    }

    /// Puts passwords that nobody can read here away, so that new ones can be saved.
    pub fn new_secrets(&self) -> oneshot::Receiver<Saved> {
        self.flags.used.store(true, Ordering::SeqCst);
        self.send(Job::NewSecrets)
    }

    /// The answer to what was found. The receiver gets what is there now, whether the answer
    /// was carried out or not.
    pub fn answer(&self, answer: Answer) -> oneshot::Receiver<Step> {
        if answer.writes() {
            self.flags.used.store(true, Ordering::SeqCst);
        }
        self.send(|step| Job::Answer(answer, step))
    }

    /// The user does not want to wait for the disk any more.
    pub fn abandon(&self) {
        self.flags.abandoned.store(true, Ordering::SeqCst);
    }

    /// The program is to start again when it has ended.
    pub fn restart(&self) {
        self.flags.restart.store(true, Ordering::SeqCst);
    }

    fn send<T>(&self, job: impl FnOnce(oneshot::Sender<T>) -> Job) -> oneshot::Receiver<T> {
        let (answer, receiver) = oneshot::channel();
        // Without the thread the job is dropped here, and the answer with it.
        let _ = self.jobs.send(job(answer));
        receiver
    }

    /// A saver without a thread: the test gets the jobs and does what it wants with them.
    #[cfg(test)]
    pub fn idle() -> (Self, tests::Jobs) {
        let (jobs, waiting) = channel();
        let (news, _) = mpsc::unbounded_channel();
        let flags = Arc::<Flags>::default();
        let test = tests::Jobs::new(waiting, flags.clone());
        (Self { jobs, news, flags }, test)
    }
}

/// An answer is dropped if there is no store: nothing was saved.
fn work(
    folder: &mut Folder,
    jobs: &Receiver<Job>,
    news: &mpsc::UnboundedSender<News>,
    flags: &Flags,
) {
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Save(part, answer) => {
                let is_document = matches!(part, Part::Connections { .. });
                let Some(saved) = folder.save(part) else {
                    continue;
                };
                if is_document {
                    let mut document = flags.document();
                    document.done += 1;
                    document.failed = saved.as_ref().err().cloned();
                }
                let _ = answer.send(saved.map(|warnings| {
                    if !warnings.is_empty() {
                        let _ = news.send(News::Warnings(warnings));
                    }
                }));
            }
            Job::KeepMine(file, answer) => {
                folder.keep_mine(file).map(|kept| answer.send(kept));
            }
            Job::NewSecrets(answer) => {
                folder.new_secrets().map(|done| answer.send(done));
            }
            Job::Answer(given, answer) => {
                folder.answer(given).map(|step| answer.send(step).is_ok());
            }
            Job::End => return,
        }
    }
}

#[cfg(test)]
pub mod tests;

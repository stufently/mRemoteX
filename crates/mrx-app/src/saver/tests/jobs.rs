//! The other end of a saver without a thread.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;

use secrecy::ExposeSecret as _;

use super::*;

impl Changed {
    /// Without open files that are left.
    pub fn new(is_on: bool, result: Result<Vec<Warning>, NotChanged>) -> Self {
        Self {
            is_on,
            result,
            still_open: Vec::new(),
        }
    }
}

pub struct Jobs {
    waiting: Receiver<Job>,
    flags: Arc<Flags>,
    passwords: RefCell<Vec<(String, oneshot::Sender<Step>)>>,
    sessions: RefCell<VecDeque<(SessionState, oneshot::Sender<bool>)>>,
}

impl Jobs {
    pub(in crate::saver) fn new(waiting: Receiver<Job>, flags: Arc<Flags>) -> Self {
        Self {
            waiting,
            flags,
            passwords: RefCell::default(),
            sessions: RefCell::default(),
        }
    }

    /// The oldest job. Those of the open tabs come at any time, so they are kept for
    /// `session`.
    fn job(&self) -> Option<Job> {
        loop {
            match self.waiting.try_recv().ok()? {
                Job::Session(session, answer) => {
                    self.sessions.borrow_mut().push_back((session, answer));
                }
                job => return Some(job),
            }
        }
    }

    /// The oldest save of the open tabs.
    pub fn session(&self) -> Option<(SessionState, oneshot::Sender<bool>)> {
        assert!(self.job().is_none(), "another job");
        self.sessions.borrow_mut().pop_front()
    }

    /// All that were sent. They are still being checked.
    pub fn passwords(&self) -> Vec<String> {
        let mut passwords = self.passwords.borrow_mut();
        for job in self.waiting.try_iter() {
            let Job::Answer(Answer::Unlock(password), answer) = job else {
                panic!("another job");
            };
            passwords.push((password.expose_secret().to_owned(), answer));
        }
        passwords.iter().map(|(text, _)| text.clone()).collect()
    }

    /// The oldest job: a save of the tree, "Keep mine" or the start of new passwords.
    pub fn next(&self) -> Option<oneshot::Sender<Saved>> {
        match self.job()? {
            Job::Save(Part::Connections { .. }, answer)
            | Job::KeepMine(_, answer)
            | Job::NewSecrets(answer) => Some(answer),
            _ => panic!("another job"),
        }
    }

    /// The question about files. Panics if it is another job.
    pub fn extra_files(&self) -> Option<oneshot::Sender<Result<ExtraInfo, String>>> {
        match self.job()? {
            Job::ExtraFiles(answer) => Some(answer),
            _ => panic!("another job"),
        }
    }

    /// The oldest change of the master password, with what is saved before it.
    pub fn master(&self) -> Option<(Vec<Part>, MasterChange, oneshot::Sender<Changed>)> {
        match self.job()? {
            Job::Master(first, change, answer) => Some((first, change, answer)),
            _ => panic!("another job"),
        }
    }

    pub fn is_abandoned(&self) -> bool {
        self.flags.abandoned.load(Ordering::SeqCst)
    }
}

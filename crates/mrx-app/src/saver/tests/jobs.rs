//! The other end of a saver without a thread.

use std::cell::RefCell;

use secrecy::ExposeSecret as _;

use super::*;

pub struct Jobs {
    waiting: Receiver<Job>,
    flags: Arc<Flags>,
    passwords: RefCell<Vec<(String, oneshot::Sender<Step>)>>,
}

impl Jobs {
    pub(in crate::saver) fn new(waiting: Receiver<Job>, flags: Arc<Flags>) -> Self {
        Self {
            waiting,
            flags,
            passwords: RefCell::default(),
        }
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
        match self.waiting.try_recv().ok()? {
            Job::Save(Part::Connections { .. }, answer)
            | Job::KeepMine(_, answer)
            | Job::NewSecrets(answer) => Some(answer),
            _ => panic!("another job"),
        }
    }

    pub fn is_abandoned(&self) -> bool {
        self.flags.abandoned.load(Ordering::SeqCst)
    }
}

//! Questions of logins: from the sessions to the window, and the answers that may be saved.

mod refusals;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mrx_core::{AuthKind, SecretKind};
use mrx_ssh::{LoginPrompt, LoginQuestion, Refused};
use secrecy::SecretString;
use tokio::sync::{mpsc, oneshot};

use crate::login_target::Target;
pub use refusals::{Refusals, Verdict, Who};

/// A question and the way back to the session.
pub struct Asked {
    /// The login that asks. A tab has a new one after each connection.
    pub login: u64,
    pub question: LoginQuestion,
    pub answer: oneshot::Sender<Option<Vec<SecretString>>>,
}

/// Asks for one login of one tab.
pub struct TabPrompt {
    pub login: u64,
    pub user: String,
    /// The server in the tree. None: nothing is offered for saving.
    target: Option<Target>,
    /// To be saved when the server has let the user in.
    typed: Mutex<Option<(SecretKind, SecretString)>>,
    pub verdict: Verdict,
    has_no_answer: AtomicBool,
    questions: mpsc::UnboundedSender<Asked>,
}

impl TabPrompt {
    /// The last question is still open. A refusal of the user does not change that: the session can
    /// have lost its connection just before it.
    pub fn has_no_answer(&self) -> bool {
        self.has_no_answer.load(Ordering::Relaxed)
    }

    /// Call it before the answer goes to the session, but not if the user cancels the login.
    pub fn answered(&self) {
        self.has_no_answer.store(false, Ordering::Relaxed);
    }

    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    /// What the answer can be saved as. Only the password of the account and the passphrase of
    /// the first key: never what a server asks for, which can be a one-time code.
    pub fn offer(&self, question: &LoginQuestion) -> Option<SecretKind> {
        let target = self.target.as_ref()?;
        match question {
            LoginQuestion::Password { .. } if target.auth == AuthKind::Password => {
                Some(SecretKind::Password)
            }
            LoginQuestion::Passphrase { path, .. } if target.has_key(path) => {
                Some(SecretKind::Passphrase)
            }
            _ => None,
        }
    }

    /// Call it before the answer goes to the session. None: the user does not want to save it.
    pub fn keep(&self, typed: Option<(SecretKind, SecretString)>) {
        *self.typed() = typed;
    }

    /// Call it after the login.
    pub fn take(&self) -> Option<(SecretKind, SecretString)> {
        self.typed().take()
    }

    fn typed(&self) -> MutexGuard<'_, Option<(SecretKind, SecretString)>> {
        self.typed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl LoginPrompt for TabPrompt {
    fn ask(&self, question: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        let (answer, receiver) = oneshot::channel();
        self.has_no_answer.store(true, Ordering::Relaxed);
        // Without a window the sender is dropped here, which cancels the login.
        let _ = self.questions.send(Asked {
            login: self.login,
            question,
            answer,
        });
        receiver
    }

    fn refused(&self, what: Refused<'_>) {
        if what == (Refused::Password { saved: true }) {
            self.verdict.refused();
        }
        let target = self.target.as_ref();
        let wrong = match what {
            Refused::Password { .. } => SecretKind::Password,
            Refused::Passphrase(path) if target.is_some_and(|target| target.has_key(path)) => {
                SecretKind::Passphrase
            }
            Refused::Passphrase(_) => return,
        };
        self.typed().take_if(|(kind, _)| *kind == wrong);
    }

    fn may_send_saved(&self) -> bool {
        self.verdict.may_send_saved()
    }
}

/// The questions of all logins in the order of their arrival. The window shows one of them.
pub struct Logins {
    pub refusals: Refusals,
    entries: VecDeque<(u64, Asked)>,
    last_id: u64,
    last_login: u64,
    questions: mpsc::UnboundedSender<Asked>,
}

impl Logins {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new() -> (Self, mpsc::UnboundedReceiver<Asked>) {
        let (questions, receiver) = mpsc::unbounded_channel();
        let logins = Self {
            refusals: Refusals::default(),
            entries: VecDeque::new(),
            last_id: 0,
            last_login: 0,
            questions,
        };
        (logins, receiver)
    }

    /// For a new login.
    pub fn prompt(&mut self, user: String, target: Option<Target>, verdict: Verdict) -> TabPrompt {
        self.last_login += 1;
        TabPrompt {
            login: self.last_login,
            user,
            target,
            typed: Mutex::default(),
            verdict,
            has_no_answer: AtomicBool::new(false),
            questions: self.questions.clone(),
        }
    }

    pub fn push(&mut self, asked: Asked) {
        self.last_id += 1;
        self.entries.push_back((self.last_id, asked));
    }

    /// The first one of a login for which this is so.
    pub fn next(&self, may_show: impl Fn(u64) -> bool) -> Option<(u64, &Asked)> {
        let mut entries = self.entries.iter();
        let next = entries.find(|(_, asked)| may_show(asked.login));
        next.map(|(id, asked)| (*id, asked))
    }

    pub fn has(&self, id: u64) -> bool {
        self.entries.iter().any(|(other, _)| *other == id)
    }

    /// None: the question is gone already.
    pub fn take(&mut self, id: u64) -> Option<Asked> {
        let index = self.entries.iter().position(|(other, _)| *other == id)?;
        self.entries.remove(index).map(|(_, asked)| asked)
    }

    /// The login has come to its end.
    pub fn end(&mut self, login: u64) {
        self.entries.retain(|(_, asked)| asked.login != login);
    }

    /// Removes the questions that no session waits for any more.
    pub fn drop_abandoned(&mut self) {
        self.entries.retain(|(_, asked)| !asked.answer.is_closed());
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

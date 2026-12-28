//! Questions about host keys: from the sessions to the window.

mod dialog;

use std::collections::VecDeque;

use mrx_ssh::{HostId, HostKeyPrompt, HostKeyQuestion};
use tokio::sync::{mpsc, oneshot};

pub use dialog::open as open_dialog;

/// A question and the way back to the session.
pub struct Asked {
    /// Whose session asks.
    pub tab: Option<u64>,
    pub question: HostKeyQuestion,
    pub answer: oneshot::Sender<bool>,
}

/// Passes the questions of the sessions to the window.
pub struct WindowPrompt {
    questions: mpsc::UnboundedSender<Asked>,
    tab: Option<u64>,
}

impl WindowPrompt {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new() -> (Self, mpsc::UnboundedReceiver<Asked>) {
        let (questions, receiver) = mpsc::unbounded_channel();
        let prompt = Self {
            questions,
            tab: None,
        };
        (prompt, receiver)
    }

    pub fn of_tab(&self, tab: u64) -> Self {
        Self {
            questions: self.questions.clone(),
            tab: Some(tab),
        }
    }
}

impl HostKeyPrompt for WindowPrompt {
    fn ask(&self, question: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (answer, receiver) = oneshot::channel();
        // Without a window the sender is dropped here, which means "no".
        let _ = self.questions.send(Asked {
            tab: self.tab,
            question,
            answer,
        });
        receiver
    }
}

/// What the user has to see about the key of a server.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Notice {
    Unknown {
        host: HostId,
        algorithm: String,
        fingerprint: String,
    },
    Changed {
        host: HostId,
        old: String,
        new: String,
    },
    /// The user wants to trust the new key.
    Replace {
        host: HostId,
        old: String,
        new: String,
    },
}

struct Entry {
    id: u64,
    notice: Notice,
    /// The sessions that wait for the answer. Only a question of a session has them.
    answers: Vec<oneshot::Sender<bool>>,
    /// The tabs that have brought it by connecting without a person: it waits until one of them is
    /// on the screen. None: a person has.
    from: Vec<Option<u64>>,
}

/// Notices in the order of their arrival. The window shows one of them.
#[derive(Default)]
pub struct Notices {
    entries: VecDeque<Entry>,
    next_id: u64,
}

impl Notices {
    /// Sessions that ask about the same key of the same server share a notice. For `from` see
    /// `Entry`.
    pub fn ask(&mut self, asked: Asked, from: Option<u64>) {
        let HostKeyQuestion {
            host,
            algorithm,
            fingerprint,
        } = asked.question;
        let notice = Notice::Unknown {
            host,
            algorithm,
            fingerprint,
        };
        self.entry(notice, from).answers.push(asked.answer);
    }

    pub fn changed(&mut self, host: HostId, old: String, new: String, from: Option<u64>) {
        self.entry(Notice::Changed { host, old, new }, from);
    }

    pub fn replace(&mut self, host: HostId, old: String, new: String) {
        self.entry(Notice::Replace { host, old, new }, None);
    }

    /// The server has shown its trusted key again, so there is nothing to replace.
    pub fn drop_replace(&mut self, server: &HostId) {
        self.entries.retain(
            |entry| !matches!(&entry.notice, Notice::Replace { host, .. } if host == server),
        );
    }

    /// The tab is closed.
    pub fn forget(&mut self, tab: u64) {
        self.entries.retain_mut(|entry| {
            entry.from.retain(|from| *from != Some(tab));
            !entry.from.is_empty()
        });
    }

    fn entry(&mut self, notice: Notice, from: Option<u64>) -> &mut Entry {
        let same = self.entries.iter().position(|entry| entry.notice == notice);
        let index = same.unwrap_or_else(|| {
            self.next_id += 1;
            self.entries.push_back(Entry {
                id: self.next_id,
                notice,
                answers: Vec::new(),
                from: Vec::new(),
            });
            self.entries.len() - 1
        });
        let entry = &mut self.entries[index];
        entry.from.push(from);
        entry
    }

    /// Answers the sessions of this notice, and only them, and removes it.
    pub fn resolve(&mut self, id: u64, agreed: bool) -> Option<Notice> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        let entry = self.entries.remove(index)?;
        for answer in entry.answers {
            // The session may be gone by now.
            let _ = answer.send(agreed);
        }
        Some(entry.notice)
    }

    /// Removes the questions that no session waits for any more.
    pub fn drop_abandoned(&mut self) {
        self.entries.retain_mut(|entry| {
            entry.answers.retain(|answer| !answer.is_closed());
            !entry.answers.is_empty() || !matches!(entry.notice, Notice::Unknown { .. })
        });
    }

    pub fn has_questions(&self) -> bool {
        self.entries.iter().any(|entry| !entry.answers.is_empty())
    }

    /// Whether a session of this tab waits for an answer without a person.
    pub fn asks(&self, tab: u64) -> bool {
        let mut entries = self.entries.iter();
        entries.any(|entry| !entry.answers.is_empty() && entry.from.contains(&Some(tab)))
    }

    pub fn has(&self, id: u64) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    /// The first one that may be shown while this tab is on the screen.
    pub fn next(&self, on_screen: Option<u64>) -> Option<(u64, &Notice)> {
        let may_show = |from: &Option<u64>| from.is_none() || *from == on_screen;
        let mut entries = self.entries.iter();
        let next = entries.find(|entry| entry.from.iter().any(may_show))?;
        Some((next.id, &next.notice))
    }
}

#[cfg(test)]
mod tests;

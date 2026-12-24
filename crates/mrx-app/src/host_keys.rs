//! Questions about host keys: from the sessions to the window.

mod dialog;

use std::collections::VecDeque;

use mrx_ssh::{HostId, HostKeyPrompt, HostKeyQuestion};
use tokio::sync::{mpsc, oneshot};

pub use dialog::open as open_dialog;

/// A question and the way back to the session.
pub struct Asked {
    pub question: HostKeyQuestion,
    pub answer: oneshot::Sender<bool>,
}

/// Passes the questions of all sessions to the window.
pub struct WindowPrompt(mpsc::UnboundedSender<Asked>);

impl WindowPrompt {
    /// The receiver works on the GUI thread: it needs no runtime.
    pub fn new() -> (Self, mpsc::UnboundedReceiver<Asked>) {
        let (questions, receiver) = mpsc::unbounded_channel();
        (Self(questions), receiver)
    }
}

impl HostKeyPrompt for WindowPrompt {
    fn ask(&self, question: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (answer, receiver) = oneshot::channel();
        // Without a window the sender is dropped here, which means "no".
        let _ = self.0.send(Asked { question, answer });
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
}

struct Entry {
    id: u64,
    notice: Notice,
    /// The sessions that wait for the answer. None for a changed key.
    answers: Vec<oneshot::Sender<bool>>,
}

/// Notices in the order of their arrival. The window shows the first one.
#[derive(Default)]
pub struct Notices {
    entries: VecDeque<Entry>,
    next_id: u64,
}

impl Notices {
    /// Sessions that ask about the same key of the same server share a notice.
    pub fn ask(&mut self, asked: Asked) {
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
        self.entry(notice).answers.push(asked.answer);
    }

    pub fn changed(&mut self, host: HostId, old: String, new: String) {
        self.entry(Notice::Changed { host, old, new });
    }

    fn entry(&mut self, notice: Notice) -> &mut Entry {
        let same = self.entries.iter().position(|entry| entry.notice == notice);
        let index = same.unwrap_or_else(|| {
            self.next_id += 1;
            self.entries.push_back(Entry {
                id: self.next_id,
                notice,
                answers: Vec::new(),
            });
            self.entries.len() - 1
        });
        &mut self.entries[index]
    }

    /// Answers the sessions of this notice, and only them, and removes it.
    pub fn resolve(&mut self, id: u64, trusted: bool) {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return;
        };
        for answer in self
            .entries
            .remove(index)
            .into_iter()
            .flat_map(|e| e.answers)
        {
            // The session may be gone by now.
            let _ = answer.send(trusted);
        }
    }

    /// Removes the questions that no session waits for any more.
    pub fn drop_abandoned(&mut self) {
        self.entries.retain_mut(|entry| {
            entry.answers.retain(|answer| !answer.is_closed());
            !entry.answers.is_empty() || matches!(entry.notice, Notice::Changed { .. })
        });
    }

    pub fn has_questions(&self) -> bool {
        self.entries.iter().any(|entry| !entry.answers.is_empty())
    }

    pub fn first(&self) -> Option<(u64, &Notice)> {
        self.entries.front().map(|entry| (entry.id, &entry.notice))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Answer = oneshot::Receiver<bool>;

    struct Fixture {
        prompt: WindowPrompt,
        asked: mpsc::UnboundedReceiver<Asked>,
        notices: Notices,
    }

    impl Fixture {
        fn new() -> Self {
            let (prompt, asked) = WindowPrompt::new();
            Self {
                prompt,
                asked,
                notices: Notices::default(),
            }
        }

        fn ask(&mut self, port: u16, algorithm: &str, fingerprint: &str) -> Answer {
            let answer = self.prompt.ask(HostKeyQuestion {
                host: HostId::new("web-01", port),
                algorithm: algorithm.into(),
                fingerprint: fingerprint.into(),
            });
            self.notices.ask(self.asked.try_recv().unwrap());
            answer
        }

        fn first(&self) -> u64 {
            self.notices.first().unwrap().0
        }
    }

    #[test]
    fn an_answer_counts_for_one_key_of_one_server() {
        let mut fixture = Fixture::new();
        let mut same: Vec<_> = (0..10).map(|_| fixture.ask(22, "ed25519", "A")).collect();
        let mut others = [
            fixture.ask(22, "ed25519", "B"),
            fixture.ask(2222, "ed25519", "A"),
            fixture.ask(22, "rsa", "A"),
        ];
        assert_eq!(fixture.notices.entries.len(), 4);

        let first = fixture.first();
        fixture.notices.resolve(first, true);
        assert!(same.iter_mut().all(|answer| answer.try_recv() == Ok(true)));
        for other in &mut others {
            assert_eq!(other.try_recv(), Err(oneshot::error::TryRecvError::Empty));
        }
        // A second answer to the same question reaches nobody.
        fixture.notices.resolve(first, true);
        assert_eq!(fixture.notices.entries.len(), 3);
        for other in &mut others {
            let id = fixture.first();
            fixture.notices.resolve(id, false);
            assert_eq!(other.try_recv(), Ok(false));
        }
        assert!(fixture.notices.first().is_none());
    }

    #[test]
    fn a_question_without_sessions_disappears() {
        let mut fixture = Fixture::new();
        let first = fixture.ask(22, "ed25519", "A");
        let second = fixture.ask(22, "ed25519", "A");
        drop(first);
        fixture.notices.drop_abandoned();
        assert!(fixture.notices.has_questions());
        drop(second);
        let host = HostId::new("web-01", 22);
        fixture
            .notices
            .changed(host.clone(), "A".into(), "B".into());
        fixture.notices.changed(host, "A".into(), "B".into());
        fixture.notices.drop_abandoned();
        assert!(!fixture.notices.has_questions());
        // The changed key stays until the user has seen it, once.
        assert_eq!(fixture.notices.entries.len(), 1);
        let id = fixture.first();
        fixture.notices.resolve(id, false);
        assert!(fixture.notices.first().is_none());
    }

    #[test]
    fn no_window_means_no() {
        let Fixture { prompt, asked, .. } = Fixture::new();
        drop(asked);
        let mut answer = prompt.ask(HostKeyQuestion {
            host: HostId::new("web-01", 22),
            algorithm: "ed25519".into(),
            fingerprint: "A".into(),
        });
        assert_eq!(answer.try_recv(), Err(oneshot::error::TryRecvError::Closed));
    }
}

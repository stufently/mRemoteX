//! The way of a question from a session to the window.

use mrx_ssh::{HostKeyPrompt, HostKeyQuestion};
use tokio::sync::{mpsc, oneshot};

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

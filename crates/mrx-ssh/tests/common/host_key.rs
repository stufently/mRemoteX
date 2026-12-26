//! Questions about the key of the server, answered by the test or with yes.

use std::sync::Arc;

use mrx_ssh::{HostKeyPrompt, HostKeyQuestion};
use tokio::sync::{mpsc, oneshot};

/// Passes each question to the test.
pub struct AskTest(mpsc::UnboundedSender<(HostKeyQuestion, oneshot::Sender<bool>)>);

pub type Questions = mpsc::UnboundedReceiver<(HostKeyQuestion, oneshot::Sender<bool>)>;

impl AskTest {
    pub fn new() -> (Arc<Self>, Questions) {
        let (sender, questions) = mpsc::unbounded_channel();
        (Arc::new(Self(sender)), questions)
    }
}

impl HostKeyPrompt for AskTest {
    fn ask(&self, question: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (answer, receiver) = oneshot::channel();
        let _ = self.0.send((question, answer));
        receiver
    }
}

pub struct TrustAll;

impl HostKeyPrompt for TrustAll {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (answer, receiver) = oneshot::channel();
        let _ = answer.send(true);
        receiver
    }
}

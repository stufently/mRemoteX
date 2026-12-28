//! Questions during a login, answered by the test.

use std::sync::{Arc, Mutex};

use mrx_ssh::{ConnectRequest, HostKeyStore, LoginPrompt, LoginQuestion, Refused};
use secrecy::SecretString;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use super::{PATIENCE, TestSession, TrustAll};

pub type Answer = oneshot::Sender<Option<Vec<SecretString>>>;

struct AskTest {
    questions: mpsc::UnboundedSender<(LoginQuestion, Answer)>,
    refused: Arc<Mutex<Vec<String>>>,
    may_send_saved: bool,
}

impl LoginPrompt for AskTest {
    fn ask(&self, question: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        let (answer, receiver) = oneshot::channel();
        let _ = self.questions.send((question, answer));
        receiver
    }

    fn refused(&self, what: Refused<'_>) {
        let what = match what {
            Refused::Password { saved: true } => "saved password".to_owned(),
            Refused::Password { saved: false } => "password".to_owned(),
            Refused::Passphrase(path) => path.display().to_string(),
        };
        self.refused.lock().unwrap().push(what);
    }

    fn may_send_saved(&self) -> bool {
        self.may_send_saved
    }
}

/// The questions of one session, in order.
pub struct LoginQuestions(
    mpsc::UnboundedReceiver<(LoginQuestion, Answer)>,
    Arc<Mutex<Vec<String>>>,
);

impl LoginQuestions {
    pub async fn next(&mut self) -> (LoginQuestion, Answer) {
        let question = timeout(PATIENCE, self.0.recv()).await;
        question.expect("no question").expect("the session is over")
    }

    /// The next question must be for the password. Gives `retry`.
    pub async fn password(&mut self) -> (bool, Answer) {
        match self.next().await {
            (LoginQuestion::Password { retry, user, .. }, answer) => {
                assert_eq!(user, "mrx");
                (retry, answer)
            }
            (question, _) => panic!("{question:?}"),
        }
    }

    /// The next question must come from the server. Gives its prompts.
    pub async fn server(&mut self) -> (Vec<String>, Answer) {
        match self.next().await {
            (LoginQuestion::Server { prompts, .. }, answer) => (
                prompts.into_iter().map(|prompt| prompt.text).collect(),
                answer,
            ),
            (question, _) => panic!("{question:?}"),
        }
    }

    /// What the session has called wrong since the last call: "saved password",
    /// "password" for a typed one, or the path of a key.
    pub fn refused(&self) -> Vec<String> {
        std::mem::take(&mut *self.1.lock().unwrap())
    }

    pub fn assert_none(&mut self) {
        if let Ok((question, _)) = self.0.try_recv() {
            panic!("one question too many: {question:?}");
        }
    }
}

pub fn answer(sender: Answer, texts: &[&str]) {
    let answers = texts.iter().map(|text| (*text).into()).collect();
    sender.send(Some(answers)).expect("somebody waits for it");
}

impl TestSession {
    /// Trusts every host. The test answers the questions of the login.
    pub fn start_asking(
        request: ConnectRequest,
        keys: Arc<HostKeyStore>,
    ) -> (Self, LoginQuestions) {
        Self::start_asking_if(true, request, keys)
    }

    /// The same, and the test says whether the saved password may go out.
    pub fn start_asking_if(
        may_send_saved: bool,
        request: ConnectRequest,
        keys: Arc<HostKeyStore>,
    ) -> (Self, LoginQuestions) {
        let (sender, questions) = mpsc::unbounded_channel();
        let refused = Arc::<Mutex<Vec<String>>>::default();
        let login = Arc::new(AskTest {
            questions: sender,
            refused: refused.clone(),
            may_send_saved,
        });
        let session = Self::spawn(request, keys, Arc::new(TrustAll), login, None);
        (session, LoginQuestions(questions, refused))
    }
}

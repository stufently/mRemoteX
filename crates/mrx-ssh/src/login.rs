//! What only the user can answer during a login: a password, a passphrase, a code.

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};

use secrecy::SecretString;
use tokio::sync::oneshot;

use crate::error::SshError;
use crate::hostkey::HostId;

/// No question contains a secret. The texts of the server are short and have no
/// character that could hide or reorder what is around them.
pub enum LoginQuestion {
    /// The password of the account. `retry`: the server has refused one already.
    Password {
        host: HostId,
        user: String,
        retry: bool,
    },
    /// The passphrase of this key file and of no other. `retry`: the last one was wrong.
    /// The path is the one of the request, as it is.
    Passphrase { path: PathBuf, retry: bool },
    /// The server itself asks, for example for a one-time code. One answer for each prompt.
    Server {
        host: HostId,
        name: String,
        instructions: String,
        prompts: Vec<ServerPrompt>,
    },
}

pub struct ServerPrompt {
    pub text: String,
    /// May the answer be shown while it is typed?
    pub echo: bool,
}

/// Without the texts: a server can repeat a secret in them.
impl fmt::Debug for LoginQuestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Password { retry, .. } => write!(f, "Password (retry: {retry})"),
            Self::Passphrase { retry, .. } => write!(f, "Passphrase (retry: {retry})"),
            Self::Server { prompts, .. } => {
                let echo: Vec<_> = prompts.iter().map(|prompt| prompt.echo).collect();
                write!(f, "Server ({} prompts, echo: {echo:?})", prompts.len())
            }
        }
    }
}

/// An answer that was wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused<'a> {
    /// `saved`: it was the one of the request, and nobody has typed it.
    Password { saved: bool },
    /// Of this key file.
    Passphrase(&'a Path),
}

/// Asks the user for what the login needs.
pub trait LoginPrompt: Send + Sync + 'static {
    /// Must not block. One answer for a password or a passphrase, otherwise one for each
    /// prompt. `None`, a dropped sender or another number of answers cancels the login.
    /// The sender sees the receiver closed when the session no longer needs the answer.
    fn ask(&self, question: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>>;

    /// What was sent last was wrong, whether somebody has typed it or it was saved. Comes
    /// before the next question. The login can still work in another way, so `Connected`
    /// alone does not make an answer right.
    fn refused(&self, _: Refused<'_>) {}

    /// Asked just before the saved password goes to the server. `false`: the user is asked for
    /// one instead.
    fn may_send_saved(&self) -> bool {
        true
    }
}

/// Nobody is there to answer: a login that needs a question is cancelled.
pub struct NoLogin;

impl LoginPrompt for NoLogin {
    fn ask(&self, _: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        let (answer, receiver) = oneshot::channel();
        let _ = answer.send(None);
        receiver
    }
}

/// Waits for exactly `count` answers. `gone` ends when nobody needs them any more
/// because the server has left. What is already said counts first: a refusal must not look like
/// a lost connection, and an answer finds out when it is sent.
pub(crate) async fn ask(
    prompt: &dyn LoginPrompt,
    question: LoginQuestion,
    count: usize,
    gone: impl Future<Output = ()>,
) -> Result<Vec<SecretString>, SshError> {
    let receiver = prompt.ask(question);
    let answers = tokio::select! {
        biased;
        answers = receiver => answers,
        () = gone => return Err(SshError::ConnectionLost),
    };
    match answers {
        Ok(Some(answers)) if answers.len() == count => Ok(answers),
        _ => Err(SshError::LoginCancelled),
    }
}

/// For a question with one answer.
pub(crate) async fn ask_one(
    prompt: &dyn LoginPrompt,
    question: LoginQuestion,
    gone: impl Future<Output = ()>,
) -> Result<SecretString, SshError> {
    one(ask(prompt, question, 1, gone).await?)
}

/// The answer to a question that has one.
pub(crate) fn one(answers: Vec<SecretString>) -> Result<SecretString, SshError> {
    answers.into_iter().next().ok_or(SshError::LoginCancelled)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Says this at once, or nothing.
    struct Says(Mutex<Option<oneshot::Receiver<Option<Vec<SecretString>>>>>);

    impl LoginPrompt for Says {
        fn ask(&self, _: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
            self.0.lock().unwrap().take().unwrap()
        }
    }

    /// A server can ask and hang up at once. If a refusal were lost then, the login would look
    /// like a broken connection and begin again.
    #[tokio::test]
    async fn an_answer_counts_also_when_the_server_has_left() {
        type Answer = oneshot::Sender<Option<Vec<SecretString>>>;
        type Say = fn(Answer) -> Option<Answer>;
        let cancels: Say = |answer| answer.send(None).err().and(None);
        let goes: Say = |_| None;
        let types: Say = |answer| answer.send(Some(vec!["typed".into()])).err().and(None);
        let waits: Say = Some;
        for (what, say, expected) in [
            ("cancels", cancels, "cancelled"),
            ("goes", goes, "cancelled"),
            ("types", types, "answer"),
            ("waits", waits, "lost"),
        ] {
            let (answer, receiver) = oneshot::channel();
            let _open = say(answer);
            let prompt = Says(Mutex::new(Some(receiver)));
            let question = LoginQuestion::Passphrase {
                path: "key".into(),
                retry: false,
            };
            let end = match ask(&prompt, question, 1, std::future::ready(())).await {
                Ok(_) => "answer",
                Err(SshError::LoginCancelled) => "cancelled",
                Err(SshError::ConnectionLost) => "lost",
                Err(_) => "another error",
            };
            assert_eq!(end, expected, "{what}");
        }
    }

    #[test]
    fn debug_shows_no_text_of_the_server() {
        let prompt = |text: &str, echo| ServerPrompt {
            text: text.to_owned(),
            echo,
        };
        let question = LoginQuestion::Server {
            host: HostId::new("web-01", 22),
            name: "secret-1".to_owned(),
            instructions: "secret-2".to_owned(),
            prompts: vec![prompt("secret-3", true), prompt("secret-4", false)],
        };
        let text = format!("{question:?}");
        assert!(!text.contains("secret"), "{text}");
        assert!(
            text.contains("Server") && text.contains("[true, false]"),
            "{text}"
        );
    }
}

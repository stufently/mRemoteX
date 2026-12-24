//! How a login goes with servers that sshd cannot play. They run in the test.

mod common;

use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{TestSession, TrustAll, new_store, request};
use mrx_ssh::{AuthMethod, SessionEvent, SshError};
use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Response, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use tokio::net::TcpListener;

const PASSWORD: &str = "open sesame";

#[derive(Clone, Copy)]
enum Behavior {
    /// Keyboard-interactive only, with these prompts (text, echo) in turn.
    Asks(&'static [(&'static str, bool)]),
    /// The password is right, but the server wants more.
    PasswordIsHalf,
    /// The connection breaks when the password comes.
    HangsUp,
    /// Login works. The shell writes this and the connection breaks.
    Drops(&'static str),
    /// Login works. The shell reports status 7, writes this and ends.
    StatusFirst(&'static str),
}

#[derive(Clone)]
struct Server {
    behavior: Behavior,
    prompts_sent: usize,
    received: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn next_prompt(&mut self) -> Auth {
        let Behavior::Asks(prompts) = self.behavior else {
            return Auth::reject();
        };
        let Some(prompt) = prompts.get(self.prompts_sent) else {
            return Auth::Accept;
        };
        self.prompts_sent += 1;
        let prompts = if prompt.0.is_empty() {
            Vec::new()
        } else {
            vec![(Cow::Borrowed(prompt.0), prompt.1)]
        };
        Auth::Partial {
            name: "".into(),
            instructions: "".into(),
            prompts: prompts.into(),
        }
    }
}

impl Handler for Server {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        let method = match self.behavior {
            Behavior::Asks(_) => MethodKind::KeyboardInteractive,
            _ => MethodKind::Password,
        };
        Ok(Auth::Reject {
            proceed_with_methods: Some(MethodSet::from(&[method][..])),
            partial_success: false,
        })
    }

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        self.received.lock().unwrap().push(password.to_owned());
        match self.behavior {
            Behavior::HangsUp => Err(russh::Error::Disconnect),
            Behavior::PasswordIsHalf => Ok(Auth::Reject {
                proceed_with_methods: Some(MethodSet::from(&[MethodKind::KeyboardInteractive][..])),
                partial_success: true,
            }),
            Behavior::Drops(_) | Behavior::StatusFirst(_) => Ok(Auth::Accept),
            Behavior::Asks(_) => Ok(Auth::reject()),
        }
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        _: &str,
        _: &str,
        response: Option<Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        for answer in response.into_iter().flatten() {
            let answer = String::from_utf8_lossy(&answer).into_owned();
            self.received.lock().unwrap().push(answer);
        }
        Ok(self.next_prompt())
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _: &str,
        _: u32,
        _: u32,
        _: u32,
        _: u32,
        _: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        // Some servers let the shell write before they confirm it.
        if let Behavior::Drops(text) = self.behavior {
            session.data(channel, text.as_bytes().to_vec())?;
        }
        session.channel_success(channel)?;
        if let Behavior::StatusFirst(text) = self.behavior {
            session.exit_status_request(channel, 7)?;
            session.data(channel, text.as_bytes().to_vec())?;
            return session.close(channel);
        }
        session.disconnect(russh::Disconnect::ByApplication, "", "")
    }
}

/// Logs in with PASSWORD. Gives the end of the session and what the server got.
async fn log_in(behavior: Behavior) -> (SessionEvent, Vec<String>, String) {
    let received = Arc::new(Mutex::new(Vec::new()));
    let server = Server {
        behavior,
        prompts_sent: 0,
        received: received.clone(),
    };
    let mut config = Config::default();
    config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
    config.auth_rejection_time = Duration::ZERO;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let session = russh::server::run_stream(Arc::new(config), stream, server).await;
        let _ = session.unwrap().await;
    });

    let (_dir, keys) = new_store();
    let request = request("127.0.0.1", port, AuthMethod::Password(PASSWORD.into()));
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    let received = received.lock().unwrap().clone();
    (event, received, session.output().to_owned())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_hidden_password_question_gets_the_password() {
    for prompts in [
        &[("Verification code: ", false)][..],
        &[("Password: ", true)],
        // An empty question list is confirmed, then comes a real question.
        &[("", false), ("New password: ", false)],
    ] {
        let (event, received, _) = log_in(Behavior::Asks(prompts)).await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::UnsupportedPrompt)),
            "{event:?}"
        );
        assert_eq!(received, [""; 0], "{prompts:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn password_is_not_repeated() {
    let prompts = &[("Password: ", false), ("Password: ", false)];
    let (event, received, _) = log_in(Behavior::Asks(prompts)).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::AuthFailed)),
        "{event:?}"
    );
    assert_eq!(received, [PASSWORD]);
}

#[tokio::test(flavor = "multi_thread")]
async fn second_factor_is_unsupported() {
    for behavior in [
        Behavior::PasswordIsHalf,
        Behavior::Asks(&[("Password: ", false), ("Verification code: ", false)]),
    ] {
        let (event, received, _) = log_in(behavior).await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::UnsupportedPrompt)),
            "{event:?}"
        );
        assert_eq!(received, [PASSWORD]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn lost_connection_is_not_a_wrong_password() {
    let (event, ..) = log_in(Behavior::HangsUp).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn output_before_a_broken_connection_is_kept() {
    let (event, _, output) = log_in(Behavior::Drops("last words")).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectionLost)),
        "{event:?}"
    );
    assert_eq!(output, "last words");
}

#[tokio::test(flavor = "multi_thread")]
async fn output_after_the_exit_status_is_kept() {
    let (event, _, output) = log_in(Behavior::StatusFirst("last words")).await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(7)
            }
        ),
        "{event:?}"
    );
    assert_eq!(output, "last words");
}

#[tokio::test(flavor = "multi_thread")]
async fn silent_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (_dir, keys) = new_store();
    let mut request = request("127.0.0.1", port, AuthMethod::Password(PASSWORD.into()));
    request.timeouts.handshake = Duration::from_millis(200);
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectTimeout)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn unreadable_key_file_is_reported() {
    let (dir, keys) = new_store();
    let garbage = dir.path().join("garbage");
    std::fs::write(&garbage, "not a key").unwrap();
    for path in [garbage, dir.path().join("missing")] {
        let auth = AuthMethod::KeyFile {
            path,
            passphrase: Some(PASSWORD.into()),
        };
        // Port 9 is never reached: the key is read first.
        let request = request("127.0.0.1", 9, auth);
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        let event = session.end().await;
        assert!(
            matches!(event, SessionEvent::Failed(SshError::KeyFileUnreadable)),
            "{event:?}"
        );
    }
}

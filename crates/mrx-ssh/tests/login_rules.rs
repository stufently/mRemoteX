//! How a login goes with servers that sshd cannot play. They run in the test.

mod common;

use std::borrow::Cow;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{AskTest, TestSession, TrustAll, new_store, request};
use mrx_ssh::{
    AuthMethod, ConnectRequest, HostId, HostKeyPrompt, HostKeyQuestion, HostKeyStore, SessionEvent,
    SshError, fingerprint,
};
use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Response, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet, Sig};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::time::sleep;

const PASSWORD: &str = "open sesame";
/// How long a session waits for more output after the exit of the shell.
const EXIT_SILENCE: Duration = Duration::from_secs(3);
const SLOW_OUTPUT: Duration = Duration::from_millis(1200);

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
    /// Login works. The shell reports status 7 and writes these one by one, with
    /// SLOW_OUTPUT before each. The channel stays open.
    StatusWithoutClose(&'static [&'static str]),
    /// Login works. A signal ends the shell. The channel stays open.
    SignalWithoutClose,
    /// Login works. The shell writes this and ends with status 7, or by a signal,
    /// before it is confirmed. The channel stays open.
    EndsEarly(&'static str, Option<u32>),
    /// Login works. The shell reports status 7. The channel stays open, and
    /// messages without output keep coming.
    StatusThenNoise,
    /// Login works. The shell writes this many bytes before it is confirmed.
    WritesEarly(usize),
    /// Never answers a login request.
    Stalls,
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
            Behavior::Stalls => std::future::pending().await,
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
            Behavior::Drops(_)
            | Behavior::StatusFirst(_)
            | Behavior::StatusWithoutClose(_)
            | Behavior::SignalWithoutClose
            | Behavior::EndsEarly(..)
            | Behavior::StatusThenNoise
            | Behavior::WritesEarly(_) => Ok(Auth::Accept),
            Behavior::Asks(_) | Behavior::Stalls => Ok(Auth::reject()),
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
        if let Behavior::WritesEarly(len) = self.behavior {
            session.data(channel, vec![b'e'; len])?;
            session.channel_success(channel)?;
            session.data(channel, &b" late"[..])?;
            return session.close(channel);
        }
        if let Behavior::EndsEarly(text, status) = self.behavior {
            session.data(channel, text.as_bytes().to_vec())?;
            match status {
                Some(status) => session.exit_status_request(channel, status)?,
                None => session.exit_signal_request(channel, Sig::KILL, false, "", "")?,
            }
            return session.channel_success(channel);
        }
        session.channel_success(channel)?;
        if let Behavior::StatusThenNoise = self.behavior {
            session.exit_status_request(channel, 7)?;
            let handle = session.handle();
            tokio::spawn(async move {
                while handle.xon_xoff_request(channel, true).await.is_ok() {
                    sleep(Duration::from_millis(500)).await;
                }
            });
            return Ok(());
        }
        if let Behavior::StatusFirst(text) = self.behavior {
            session.exit_status_request(channel, 7)?;
            session.data(channel, text.as_bytes().to_vec())?;
            return session.close(channel);
        }
        if let Behavior::StatusWithoutClose(texts) = self.behavior {
            session.exit_status_request(channel, 7)?;
            let handle = session.handle();
            tokio::spawn(async move {
                for text in texts {
                    sleep(SLOW_OUTPUT).await;
                    let _ = handle.data(channel, text.as_bytes().to_vec()).await;
                }
            });
            return Ok(());
        }
        if let Behavior::SignalWithoutClose = self.behavior {
            return session.exit_signal_request(channel, Sig::KILL, false, "", "");
        }
        session.disconnect(russh::Disconnect::ByApplication, "", "")
    }
}

/// Starts a server for one connection. Gives its port and what it gets.
async fn serve(behavior: Behavior) -> (u16, Arc<Mutex<Vec<String>>>) {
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
        // A client that leaves early is no concern of the server.
        if let Ok(session) = russh::server::run_stream(Arc::new(config), stream, server).await {
            let _ = session.await;
        }
    });
    (port, received)
}

fn with_password(port: u16) -> ConnectRequest {
    request("127.0.0.1", port, AuthMethod::Password(PASSWORD.into()))
}

/// Logs in with PASSWORD. Gives the end of the session, what the server got and
/// the output.
async fn log_in(behavior: Behavior) -> (SessionEvent, Vec<String>, String) {
    let (port, received) = serve(behavior).await;
    let (_dir, keys) = new_store();
    let mut session = TestSession::start(with_password(port), keys, Arc::new(TrustAll));
    let event = session.end().await;
    let received = received.lock().unwrap().clone();
    (event, received, session.output().to_owned())
}

/// The user agrees to the key, but `spoil` has changed the store file meanwhile.
/// What it returns is kept until the session has ended.
async fn agree_after<T>(spoil: impl FnOnce(&Path, &HostId) -> T) -> SessionEvent {
    let (port, received) = serve(Behavior::Drops("")).await;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("host_keys.json");
    let keys = Arc::new(HostKeyStore::open(path.clone()).unwrap());
    let (prompt, mut questions) = AskTest::new();
    let mut request = with_password(port);
    request.timeouts.save = Duration::from_secs(2);
    let mut session = TestSession::start(request, keys, prompt);
    let (question, answer) = questions.recv().await.unwrap();
    let _kept = spoil(&path, &question.host);
    answer.send(true).unwrap();
    let event = session.end().await;
    assert_eq!(*received.lock().unwrap(), [""; 0], "the password went out");
    event
}

#[tokio::test(flavor = "multi_thread")]
async fn key_trusted_elsewhere_during_the_question_wins() {
    let other = PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap();
    let event = agree_after(|path, host| {
        let store = HostKeyStore::open(path.to_owned()).unwrap();
        store.trust(host, other.public_key()).unwrap();
    })
    .await;
    match event {
        SessionEvent::Failed(SshError::HostKeyChanged { old, new }) => {
            assert_eq!(old, fingerprint(other.public_key()));
            assert_ne!(new, old);
        }
        event => panic!("{event:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn key_that_cannot_be_saved_is_not_a_refusal_of_the_user() {
    let event = agree_after(|path, _| std::fs::write(path, "garbage").unwrap()).await;
    match event {
        SessionEvent::Failed(SshError::HostKeyNotSaved(reason)) => {
            assert!(reason.contains("damaged"), "{reason}");
        }
        event => panic!("{event:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_a_key_has_a_time_limit() {
    // Without the limit it would be the lock that gives up, after 5 seconds.
    let event = agree_after(|path, _| {
        let lock = File::create(path.with_extension("json.lock")).unwrap();
        lock.try_lock().unwrap();
        lock
    })
    .await;
    match event {
        SessionEvent::Failed(SshError::HostKeyNotSaved(reason)) => {
            assert!(reason.contains("in time"), "{reason}");
        }
        event => panic!("{event:?}"),
    }
}

/// The window is gone, or a bug has lost the question.
struct NoAnswer;

impl HostKeyPrompt for NoAnswer {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        oneshot::channel().1
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_without_an_answer_means_no() {
    let (port, received) = serve(Behavior::Drops("")).await;
    let (dir, keys) = new_store();
    let mut session = TestSession::start(with_password(port), keys, Arc::new(NoAnswer));
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::HostKeyRejected)),
        "{event:?}"
    );
    assert_eq!(*received.lock().unwrap(), [""; 0], "the password went out");
    let saved = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(saved, 0, "the key was saved");
}

#[tokio::test(flavor = "multi_thread")]
async fn stalled_login_times_out() {
    let (port, _) = serve(Behavior::Stalls).await;
    let (_dir, keys) = new_store();
    let mut request = with_password(port);
    request.timeouts.auth = Duration::from_millis(200);
    let start = Instant::now();
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    // The limit of the key exchange is 15 seconds.
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "not its own limit"
    );
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectTimeout)),
        "{event:?}"
    );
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
async fn output_before_the_shell_is_bounded() {
    const MOST: usize = 64 * 1024;
    let (event, _, output) = log_in(Behavior::WritesEarly(MOST)).await;
    assert!(matches!(event, SessionEvent::Closed { .. }), "{event:?}");
    assert_eq!(output, "e".repeat(MOST) + " late");

    let (event, _, output) = log_in(Behavior::WritesEarly(MOST + 1)).await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::Protocol(_))),
        "{event:?}"
    );
    assert_eq!(output, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn output_after_the_exit_status_is_kept() {
    let start = Instant::now();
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
    assert!(
        start.elapsed() < EXIT_SILENCE,
        "a normal exit does not wait"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shell_that_has_ended_does_not_wait_for_close_forever() {
    // Together the output takes longer than the longest silence.
    let texts = &["one ", "two ", "three ", "four"];
    let start = Instant::now();
    let (event, _, output) = log_in(Behavior::StatusWithoutClose(texts)).await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(7)
            }
        ),
        "{event:?}"
    );
    assert_eq!(output, "one two three four");
    assert!(start.elapsed() >= SLOW_OUTPUT * 4 + EXIT_SILENCE);

    let (event, ..) = log_in(Behavior::SignalWithoutClose).await;
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exit_before_the_shell_is_confirmed_is_kept() {
    for status in [Some(7), None] {
        let (event, _, output) = log_in(Behavior::EndsEarly("last words", status)).await;
        match event {
            SessionEvent::Closed { exit_status } => assert_eq!(exit_status, status),
            event => panic!("{status:?}: {event:?}"),
        }
        assert_eq!(output, "last words");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_output_extends_the_wait_after_the_exit() {
    let (event, ..) = log_in(Behavior::StatusThenNoise).await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(7)
            }
        ),
        "{event:?}"
    );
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
async fn wrong_path_and_wrong_file_are_told_apart() {
    let (dir, keys) = new_store();
    let text = dir.path().join("text");
    std::fs::write(&text, "not a key").unwrap();
    let binary = dir.path().join("binary");
    std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
    for (path, is_there) in [
        (text, true),
        (binary, true),
        (dir.path().join("missing"), false),
        (dir.path().to_owned(), false),
    ] {
        let auth = AuthMethod::KeyFile {
            path,
            passphrase: Some(PASSWORD.into()),
        };
        // Port 9 is never reached: the key is read first.
        let request = request("127.0.0.1", 9, auth);
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        let event = session.end().await;
        match event {
            SessionEvent::Failed(SshError::KeyFileInvalid) => assert!(is_there),
            SessionEvent::Failed(SshError::KeyFileUnreadable) => assert!(!is_there),
            event => panic!("{event:?}"),
        }
    }
}

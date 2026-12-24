//! Sessions with the real sshd of tests/fixture. scripts/test-linux.sh starts it.

mod common;

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{
    AskTest, KEYS_AND_PASSWORD, PATIENCE, TestSession, TrustAll, env, new_store, password, request,
    to_fixture,
};
use mrx_ssh::{AuthMethod, HostId, HostKeyStatus, PtySize, SessionEvent, SshError, fingerprint};
use russh::keys::PublicKey;
use secrecy::SecretString;
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

const KEYBOARD_INTERACTIVE: u16 = 2223;
const PASSWORD_BOTH_WAYS: u16 = 2224;

fn key_file(name: &str, passphrase: Option<SecretString>) -> AuthMethod {
    AuthMethod::KeyFile {
        path: PathBuf::from(env("MRX_FIXTURE_KEYS")).join(name),
        passphrase,
    }
}

/// Forwards one connection to the fixture. The port on its far side names this
/// connection in the log of the server.
struct Relay {
    port: u16,
    far_port: oneshot::Receiver<u16>,
}

impl Relay {
    async fn start(server_port: u16) -> Self {
        let server = env("MRX_FIXTURE_HOST");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, far_port) = oneshot::channel();
        tokio::spawn(async move {
            let (mut near, _) = listener.accept().await.unwrap();
            let mut far = TcpStream::connect((server, server_port)).await.unwrap();
            let _ = sender.send(far.local_addr().unwrap().port());
            let _ = copy_bidirectional(&mut near, &mut far).await;
        });
        Self { port, far_port }
    }

    async fn log(self, server_port: u16) -> ServerLog {
        ServerLog {
            path: PathBuf::from(env("MRX_FIXTURE_LOGS")).join(format!("{server_port}.log")),
            client_port: self.far_port.await.unwrap().to_string(),
        }
    }
}

struct ServerLog {
    path: PathBuf,
    client_port: String,
}

impl ServerLog {
    fn lines(&self) -> Vec<String> {
        let log = std::fs::read_to_string(&self.path).expect("the server log");
        log.lines()
            .filter(|line| {
                let words: Vec<_> = line.split_whitespace().collect();
                words
                    .windows(2)
                    .any(|pair| pair == ["port", &self.client_port])
            })
            .map(str::to_owned)
            .collect()
    }

    async fn wait_for(&self, starts: &[&str]) {
        let found = async {
            while !self
                .lines()
                .iter()
                .any(|line| starts.iter().any(|start| line.starts_with(start)))
            {
                sleep(Duration::from_millis(50)).await;
            }
        };
        timeout(PATIENCE, found)
            .await
            .expect("a line in the server log");
    }

    /// After this the server writes nothing more about the connection.
    async fn wait_for_end(&self) {
        self.wait_for(&["Connection closed", "Connection reset", "Disconnected"])
            .await;
    }

    fn login_attempts(&self) -> Vec<String> {
        let mut lines = self.lines();
        lines.retain(|line| line.starts_with("Failed") || line.starts_with("Accepted"));
        lines
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn login_with_each_key_type() {
    let (_dir, keys) = new_store();
    for (name, encrypted) in [
        ("ed25519", false),
        ("rsa", false),
        ("ecdsa", false),
        ("ed25519-phrase", true),
        ("v2.ppk", false),
        ("v2-phrase.ppk", true),
        ("v3.ppk", false),
        ("v3-phrase.ppk", true),
    ] {
        println!("key {name}");
        let passphrase = encrypted.then(|| env("MRX_FIXTURE_PASSPHRASE").into());
        let request = to_fixture(KEYS_AND_PASSWORD, key_file(name, passphrase));
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        session.connected().await;
        session.run("echo o''k", "ok").await;
        session.handle.close();
        session.end().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn unprotected_key_ignores_a_passphrase() {
    let (_dir, keys) = new_store();
    for name in ["ed25519", "v3.ppk"] {
        let request = to_fixture(KEYS_AND_PASSWORD, key_file(name, Some("".into())));
        let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
        session.connected().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn login_with_password() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.run("echo o''k", "ok").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn backspace_removes_a_whole_letter_without_a_line_editor() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    // "-iutf8" when it is off.
    let mode = r#"case "$(stty -a)" in *" iutf8"*) echo ut''f8-on;; *) echo ut''f8-off;; esac"#;
    session.run(mode, "utf8-o").await;
    session
        .run("echo rea''dy; cat | od -An -tx1", "ready")
        .await;
    session.handle.send("дом\x7f\r\x04".into());
    session.output_with(" 0a").await;
    let output = session.output();
    assert!(output.contains("utf8-on"), "{output}");
    assert!(output.contains(" d0 b4 d0 be 0a"), "{output}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn login_with_keyboard_interactive_password() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYBOARD_INTERACTIVE, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.run("echo o''k", "ok").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn wrong_password_fails_once() {
    let (_dir, keys) = new_store();
    let relay = Relay::start(PASSWORD_BOTH_WAYS).await;
    let request = request(
        "127.0.0.1",
        relay.port,
        AuthMethod::Password("not the password".into()),
    );
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));

    // end() checks that there is one final event.
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::AuthFailed)),
        "{event:?}"
    );

    let log = relay.log(PASSWORD_BOTH_WAYS).await;
    log.wait_for_end().await;
    let attempts = log.login_attempts();
    assert_eq!(attempts.len(), 1, "{attempts:?}");
    assert!(
        attempts[0].starts_with("Failed password for mrx"),
        "{attempts:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn wrong_passphrase_is_clear_and_secret_free() {
    const WRONG: &str = "correct-horse-battery";
    let (_dir, keys) = new_store();
    for name in ["ed25519-phrase", "v2-phrase.ppk", "v3-phrase.ppk"] {
        for passphrase in [Some(WRONG), Some(""), None] {
            let auth = key_file(name, passphrase.map(Into::into));
            let request = to_fixture(KEYS_AND_PASSWORD, auth);
            let mut session = TestSession::start(request, keys.clone(), Arc::new(TrustAll));
            match session.end().await {
                SessionEvent::Failed(error) => {
                    assert!(matches!(error, SshError::WrongPassphrase), "{error:?}");
                    let texts = format!("{error} {error:?}");
                    assert!(!texts.contains(WRONG), "the error shows the passphrase");
                }
                event => panic!("{name}: {event:?}"),
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn unknown_host_waits_for_answer() {
    let (_dir, keys) = new_store();

    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let (prompt, mut questions) = AskTest::new();
    let refused = request("127.0.0.1", relay.port, password());
    let mut session = TestSession::start(refused, keys.clone(), prompt);
    let (question, answer) = questions.recv().await.unwrap();
    assert_eq!(question.host, HostId::new("127.0.0.1", relay.port));
    assert_eq!(question.algorithm, "ssh-ed25519");
    assert!(question.fingerprint.starts_with("SHA256:"));

    let log = relay.log(KEYS_AND_PASSWORD).await;
    log.wait_for(&["Connection from"]).await;
    sleep(Duration::from_millis(500)).await;
    assert_eq!(log.login_attempts(), [""; 0]);
    session.assert_quiet();

    answer.send(false).unwrap();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::HostKeyRejected)),
        "{event:?}"
    );
    log.wait_for_end().await;
    assert_eq!(log.login_attempts(), [""; 0]);

    // The refused key was not saved, so the same store asks again.
    let (prompt, mut questions) = AskTest::new();
    let accepted = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(accepted, keys.clone(), prompt);
    let (_, answer) = questions.recv().await.unwrap();
    answer.send(true).unwrap();
    session.connected().await;

    let (prompt, mut questions) = AskTest::new();
    let known = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(known, keys, prompt);
    session.connected().await;
    assert!(
        questions.try_recv().is_err(),
        "a known host was asked about"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn human_may_think_longer_than_timeout() {
    let (_dir, keys) = new_store();
    let (prompt, mut questions) = AskTest::new();
    let mut request = to_fixture(KEYS_AND_PASSWORD, password());
    request.timeouts.handshake = Duration::from_secs(1);
    let mut session = TestSession::start(request, keys, prompt);
    let (_, answer) = questions.recv().await.unwrap();
    sleep(Duration::from_secs(3)).await;
    session.assert_quiet();
    answer.send(true).unwrap();
    session.connected().await;
}

/// A local port that does not answer at all: Linux drops connection requests to
/// a listener with a full queue.
struct MuteAddress {
    port: u16,
    _listener: TcpListener,
    _queue: Vec<TcpStream>,
}

impl MuteAddress {
    async fn new() -> Self {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let listener = socket.listen(1).unwrap();
        let address = listener.local_addr().unwrap();
        let mut queue = Vec::new();
        let limit = Duration::from_millis(500);
        while let Ok(stream) = timeout(limit, TcpStream::connect(address)).await {
            queue.push(stream.unwrap());
        }
        Self {
            port: address.port(),
            _listener: listener,
            _queue: queue,
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn mute_address_times_out() {
    let mute = MuteAddress::new().await;
    let (_dir, keys) = new_store();
    let mut request = request("127.0.0.1", mute.port, password());
    request.timeouts.tcp = Duration::from_millis(300);
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Failed(SshError::ConnectTimeout)),
        "{event:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn session_outlives_the_login_timeout() {
    let (_dir, keys) = new_store();
    let mut request = to_fixture(KEYS_AND_PASSWORD, password());
    request.timeouts.auth = Duration::from_secs(2);
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    sleep(Duration::from_secs(3)).await;
    session.run("echo o''k", "ok").await;
}

async fn assert_close_is_quick(mut session: TestSession, phase: &str) {
    session.assert_quiet();
    let start = Instant::now();
    session.handle.close();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{phase}: {event:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(1), "{phase}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn close_cancels_every_phase() {
    let (_dir, keys) = new_store();
    let pause = Duration::from_millis(500);

    let mute = MuteAddress::new().await;
    let silent = request("127.0.0.1", mute.port, password());
    let session = TestSession::start(silent, keys.clone(), Arc::new(TrustAll));
    sleep(pause).await;
    assert_close_is_quick(session, "TCP connection").await;

    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let (prompt, mut questions) = AskTest::new();
    let asking = request("127.0.0.1", relay.port, password());
    let session = TestSession::start(asking, keys.clone(), prompt);
    let (_, mut answer) = questions.recv().await.unwrap();
    assert_close_is_quick(session, "host key question").await;
    timeout(pause, answer.closed())
        .await
        .expect("the question is withdrawn");
    relay.log(KEYS_AND_PASSWORD).await.wait_for_end().await;

    // russh continues in a task of its own once it knows the server's version.
    for (version, phase) in [("", "greeting"), ("SSH-2.0-mute\r\n", "key exchange")] {
        let mute = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = mute.local_addr().unwrap().port();
        let handshake = request("127.0.0.1", port, password());
        let session = TestSession::start(handshake, keys.clone(), Arc::new(TrustAll));
        let (mut server_side, _) = mute.accept().await.unwrap();
        server_side.write_all(version.as_bytes()).await.unwrap();
        sleep(pause).await;
        assert_close_is_quick(session, phase).await;
        let mut sent = Vec::new();
        match timeout(pause, server_side.read_to_end(&mut sent)).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) if error.kind() == ErrorKind::ConnectionReset => {}
            other => panic!("{phase}: the connection stays open: {other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn changed_host_key_never_asks() {
    const OTHER_KEY: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX";
    let other_key = PublicKey::from_openssh(OTHER_KEY).unwrap();
    let (_dir, keys) = new_store();
    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let host = HostId::new("127.0.0.1", relay.port);
    keys.trust(&host, &other_key).unwrap();

    let (prompt, mut questions) = AskTest::new();
    let request = request("127.0.0.1", relay.port, password());
    let mut session = TestSession::start(request, keys.clone(), prompt);
    match session.end().await {
        SessionEvent::Failed(SshError::HostKeyChanged { old, new }) => {
            assert_eq!(old, fingerprint(&other_key));
            assert!(new.starts_with("SHA256:") && new != old);
        }
        event => panic!("{event:?}"),
    }
    assert!(questions.try_recv().is_err(), "the user was asked");
    assert_eq!(keys.check(&host, &other_key), HostKeyStatus::Trusted);

    let log = relay.log(KEYS_AND_PASSWORD).await;
    log.wait_for_end().await;
    assert_eq!(log.login_attempts(), [""; 0]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn resize_reaches_remote() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.run("stty size", "24 80").await;
    session.handle.resize(PtySize {
        cols: 100,
        rows: 40,
    });
    session.run("stty size", "40 100").await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn server_close_keeps_last_output() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    session.handle.send(b"printf 'la''st'; exit 3\n".to_vec());
    let event = session.end().await;
    assert!(
        matches!(
            event,
            SessionEvent::Closed {
                exit_status: Some(3)
            }
        ),
        "{event:?}"
    );
    assert!(session.output().contains("last"), "{:?}", session.output());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn close_ends_session() {
    let (_dir, keys) = new_store();
    let relay = Relay::start(KEYS_AND_PASSWORD).await;
    let request = request("127.0.0.1", relay.port, password());
    let mut session = TestSession::start(request, keys, Arc::new(TrustAll));
    session.connected().await;
    let start = Instant::now();
    session.handle.close();
    let event = session.end().await;
    assert!(
        matches!(event, SessionEvent::Closed { exit_status: None }),
        "{event:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    // The server side ends too: no shell stays behind.
    let log = relay.log(KEYS_AND_PASSWORD).await;
    log.wait_for_end().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn replies_of_the_sink_reach_the_server() {
    let (_dir, keys) = new_store();
    let request = to_fixture(KEYS_AND_PASSWORD, password());
    // The first output is the prompt of the shell, so the reply is a command.
    let reply = Some(b"echo rep''ly\n".to_vec());
    let mut session = TestSession::start_with_reply(request, keys, Arc::new(TrustAll), reply);
    session.connected().await;
    session.output_with("reply").await;
}

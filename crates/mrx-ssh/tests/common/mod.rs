//! What the session tests share: a sink that records, prompts that answer.

// Each test binary uses a part of this.
#![allow(dead_code)]

pub mod flood;

use std::sync::Arc;
use std::time::Duration;

use mrx_ssh::{
    AuthMethod, ConnectRequest, HostKeyPrompt, HostKeyQuestion, HostKeyStore, PtySize,
    SessionEvent, SessionHandle, SessionSink, Timeouts, spawn_session,
};
use tempfile::TempDir;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

/// Long enough for a busy CI machine. Tests of speed have their own limits.
pub const PATIENCE: Duration = Duration::from_secs(30);

pub enum Seen {
    Output(Vec<u8>),
    Event(SessionEvent),
}

struct Recorder {
    seen: mpsc::UnboundedSender<Seen>,
    reply: Option<Vec<u8>>,
}

impl SessionSink for Recorder {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let _ = self.seen.send(Seen::Output(bytes.to_vec()));
        self.reply.take().unwrap_or_default()
    }

    fn on_event(&mut self, event: SessionEvent) {
        let _ = self.seen.send(Seen::Event(event));
    }
}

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

/// A store in its own directory, which goes away with the test.
pub fn new_store() -> (TempDir, Arc<HostKeyStore>) {
    let dir = tempfile::tempdir().expect("temporary directory");
    let store = HostKeyStore::open(dir.path().join("host_keys.json")).expect("the store opens");
    (dir, Arc::new(store))
}

pub fn request(host: &str, port: u16, auth: AuthMethod) -> ConnectRequest {
    ConnectRequest {
        host: host.to_owned(),
        port,
        user: "mrx".to_owned(),
        auth,
        size: PtySize { cols: 80, rows: 24 },
        timeouts: Timeouts::default(),
    }
}

/// The main sshd of tests/fixture.
pub const KEYS_AND_PASSWORD: u16 = 2222;

pub fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("no {name}: run scripts/test-linux.sh"))
}

pub fn password() -> AuthMethod {
    AuthMethod::Password(env("MRX_FIXTURE_PASSWORD").into())
}

pub fn to_fixture(port: u16, auth: AuthMethod) -> ConnectRequest {
    request(&env("MRX_FIXTURE_HOST"), port, auth)
}

pub struct TestSession {
    pub handle: SessionHandle,
    seen: mpsc::UnboundedReceiver<Seen>,
    output: String,
}

impl TestSession {
    pub fn start(
        request: ConnectRequest,
        keys: Arc<HostKeyStore>,
        prompt: Arc<dyn HostKeyPrompt>,
    ) -> Self {
        Self::start_with_reply(request, keys, prompt, None)
    }

    /// The sink answers the first output with `reply`.
    pub fn start_with_reply(
        request: ConnectRequest,
        keys: Arc<HostKeyStore>,
        prompt: Arc<dyn HostKeyPrompt>,
        reply: Option<Vec<u8>>,
    ) -> Self {
        let (sender, seen) = mpsc::unbounded_channel();
        let recorder = Box::new(Recorder {
            seen: sender,
            reply,
        });
        Self {
            handle: spawn_session(&Handle::current(), request, keys, prompt, recorder),
            seen,
            output: String::new(),
        }
    }

    async fn next(&mut self) -> Option<Seen> {
        timeout(PATIENCE, self.seen.recv())
            .await
            .expect("the session went quiet")
    }

    pub async fn connected(&mut self) {
        match self.next().await {
            Some(Seen::Event(SessionEvent::Connected)) => {}
            Some(Seen::Event(event)) => panic!("not connected: {event:?}"),
            Some(Seen::Output(_)) => panic!("output before Connected"),
            None => panic!("no event at all"),
        }
    }

    pub async fn output_with(&mut self, text: &str) {
        while !self.output.contains(text) {
            match self.next().await {
                Some(Seen::Output(bytes)) => self.output += &String::from_utf8_lossy(&bytes),
                Some(Seen::Event(event)) => panic!("no {text:?} before {event:?}"),
                None => panic!("no {text:?} and no last event"),
            }
        }
    }

    /// Runs a command and waits for `expected`, which must not be in the command:
    /// the terminal echoes it.
    pub async fn run(&mut self, command: &str, expected: &str) {
        assert!(!command.contains(expected), "the echo would pass the test");
        self.handle.send(format!("{command}\n").into_bytes());
        self.output_with(expected).await;
    }

    /// Reads to the end. The final event must be the only one of its kind and the
    /// last thing the sink sees.
    pub async fn end(&mut self) -> SessionEvent {
        let mut last = None;
        while let Some(seen) = self.next().await {
            assert!(last.is_none(), "something came after {last:?}");
            match seen {
                Seen::Output(bytes) => self.output += &String::from_utf8_lossy(&bytes),
                Seen::Event(SessionEvent::Connected) => {}
                Seen::Event(event) => last = Some(event),
            }
        }
        last.expect("a final event")
    }

    pub fn output(&self) -> &str {
        &self.output
    }

    pub fn assert_quiet(&mut self) {
        assert!(self.seen.try_recv().is_err(), "nothing was expected yet");
    }
}

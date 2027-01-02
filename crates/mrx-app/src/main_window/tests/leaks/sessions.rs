//! Sessions without a window: everything that they say, and one that breaks.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use mrx_core::{Account, Agent, NodeId, SavedSession, SavedTab, SeenEnd, SessionState};
use mrx_ssh::{
    AuthMethod, Begin, ConnectRequest, ExecLimits, ExecOutput, HostId, HostKeyPrompt,
    HostKeyQuestion, HostKeyStore, LoginPrompt, LoginQuestion, Program, PtySize, Refused,
    ServerPrompt, SessionEvent, SessionSink, Timeouts, spawn_session,
};
use secrecy::SecretString;
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::server::Server;
use super::{SECRET, tell};

const PATIENCE: Duration = Duration::from_secs(20);

/// Trusts the server and gives the same password again.
pub(super) struct User;

impl HostKeyPrompt for User {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        let (answer, receiver) = oneshot::channel();
        answer.send(true).unwrap();
        receiver
    }
}

impl LoginPrompt for User {
    fn ask(&self, question: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        tell("question", format!("{question:?}"));
        let (answer, receiver) = oneshot::channel();
        assert!(answer.send(Some(vec![SECRET.into()])).is_ok());
        receiver
    }

    fn refused(&self, what: Refused<'_>) {
        tell("question", format!("{what:?}"));
    }
}

pub(super) struct Sink {
    pub(super) breaks: bool,
    pub(super) steps: Sender<()>,
}

impl SessionSink for Sink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        assert!(!self.breaks, "{SECRET}: {bytes:?}");
        Vec::new()
    }

    fn on_event(&mut self, event: SessionEvent) {
        tell("event", format!("{event:?}"));
        match event {
            SessionEvent::Failed(error) => tell("event", error),
            SessionEvent::LoggedIn | SessionEvent::Connected | SessionEvent::Exited { .. } => {
                self.steps.send(()).unwrap();
            }
            SessionEvent::Closed { .. } => {}
        }
    }
}

/// Goes through a login that works, a program and its end, a login that is refused, a server that
/// repeats the password in its question, and a panic on the thread of a session.
pub fn run(good: &Server, bad: &Server, runtime: &Handle, keys: &Arc<HostKeyStore>) {
    let start = |server: &Server, breaks, begin| {
        let request = ConnectRequest {
            host: "127.0.0.1".to_owned(),
            port: server.port,
            user: "admin".to_owned(),
            auth: AuthMethod::Password(Some(SECRET.into())),
            size: PtySize { cols: 80, rows: 24 },
            timeouts: Timeouts::default(),
            keepalive: None,
            begin,
        };
        let (steps, events) = channel();
        let sink = Box::new(Sink { breaks, steps });
        let (key, login) = (Arc::new(User), Arc::new(User));
        let session = spawn_session(runtime, request, keys.clone(), key, login, sink);
        (session, events)
    };
    let (session, events) = start(good, false, Begin::Shell);
    events.recv_timeout(PATIENCE).expect("not connected");
    let limits = ExecLimits {
        time: PATIENCE,
        bytes: 1024,
    };
    let answer = session.exec("true", SECRET.into(), limits);
    session.close();
    wait_for_the_end(&events);
    assert_eq!(good.received(), 1);
    let error = answer.blocking_recv().unwrap().unwrap_err();
    tell("exec", format!("{error} {error:?}"));
    let output = ExecOutput {
        stdout: SECRET.into(),
        stderr: SECRET.into(),
        status: None,
    };
    let program = Program::Command(SECRET.to_owned());
    tell("exec", format!("{output:?} {program:?}"));

    // A connection that outlives its program.
    let (session, events) = start(good, false, Begin::Wait);
    events.recv_timeout(PATIENCE).expect("not logged in");
    session.start(program);
    events.recv_timeout(PATIENCE).expect("not connected");
    events.recv_timeout(PATIENCE).expect("no exit");
    session.close();
    wait_for_the_end(&events);
    assert_eq!(good.received(), 1);

    let (_session, events) = start(bad, false, Begin::Shell);
    wait_for_the_end(&events);
    assert!(bad.received() > 1, "nobody was asked again");

    let question = LoginQuestion::Server {
        host: HostId::new("127.0.0.1", bad.port),
        name: SECRET.to_owned(),
        instructions: SECRET.to_owned(),
        prompts: vec![ServerPrompt {
            text: format!("{SECRET} was wrong. Password:"),
            echo: true,
        }],
    };
    tell("question", format!("{question:?}"));

    let (_session, events) = start(good, true, Begin::Shell);
    events.recv_timeout(PATIENCE).expect("not connected");
    wait_for_the_end(&events);
    tell("panic", "the session is gone");
}

/// What is remembered of sessions of tmux: a name or a command can have a password in it.
pub fn remembered(server: NodeId) {
    let text = || SECRET.to_owned();
    let session = SavedSession {
        pid: 1,
        start: 2,
        id: 3,
        created: 4,
        name: text(),
        host: text(),
        port: 22,
        user: text(),
    };
    let account = Account {
        host: text(),
        port: 22,
        user: text(),
    };
    tell("event", format!("{session:?} {account:?}"));
    let seen = SeenEnd {
        server,
        pid: 1,
        start: 2,
        pane: 3,
        stamp: text(),
    };
    let state = SessionState {
        tabs: vec![SavedTab::Tmux { server, session }],
        folders: [(server, vec![text()])].into(),
        launch: [(Agent::Claude, text())].into(),
        clipboard: vec![(account, true)],
        seen: vec![seen],
        pinned: [(server, vec![text()])].into(),
        ..SessionState::default()
    };
    tell("event", format!("{state:?}"));
    let json = mrx_store::session_to_json(&state).unwrap();
    let json = String::from_utf8(json.to_vec()).unwrap();
    let damaged = json.replace("\"port\": 22", &format!("\"port\": \"{SECRET}\""));
    let error = mrx_store::session_from_json(damaged.as_bytes());
    let error = error.expect_err("a port that is no number");
    tell("event", format!("{error} {error:?}"));
}

/// The sink is dropped with the session.
pub(super) fn wait_for_the_end(events: &Receiver<()>) {
    let end = events.recv_timeout(PATIENCE);
    assert_eq!(end, Err(RecvTimeoutError::Disconnected));
}

//! Tabs with sessions of tmux, without a server: the test answers for tmux.

mod accounts;
mod ends;
mod losing;
mod opening;
mod saved;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use mrx_core::{NodeId, SavedSession};
use mrx_ssh::{ExecError, ExecLimits, ExecOutput, Program, PtySize};

use super::*;
use crate::terminal_view::Remote;

type Answer = Result<ExecOutput, ExecError>;

/// Takes the place of a connection and keeps what it is told to do.
#[derive(Clone, Default)]
struct Wire {
    sent: Rc<RefCell<Vec<u8>>>,
    polls: Rc<RefCell<VecDeque<Poll>>>,
    programs: Rc<RefCell<Vec<String>>>,
    closed: Rc<Cell<bool>>,
}

/// Somebody wants to know the sessions.
struct Poll {
    mark: String,
    answer: oneshot::Sender<Answer>,
}

impl Remote for Wire {
    fn send(&self, bytes: Vec<u8>) {
        self.sent.borrow_mut().extend(bytes);
    }

    fn resize(&self, _: PtySize) {}

    fn close(&self) {
        self.closed.set(true);
    }

    fn exec(
        &self,
        command: &'static str,
        stdin: Vec<u8>,
        limits: ExecLimits,
    ) -> oneshot::Receiver<Answer> {
        assert_eq!(command, "/bin/sh");
        assert_eq!((limits.time.as_secs(), limits.bytes), (10, 1024 * 1024));
        let script = String::from_utf8(stdin).unwrap();
        let mark = mark_in(&script);
        let (answer, receiver) = oneshot::channel();
        self.polls.borrow_mut().push_back(Poll { mark, answer });
        receiver
    }

    fn start(&self, program: Program) {
        let Program::Command(command) = program else {
            panic!("a shell");
        };
        self.programs.borrow_mut().push(command);
    }
}

impl Wire {
    fn sent(&self) -> String {
        String::from_utf8(self.sent.take()).unwrap()
    }

    fn polls(&self) -> usize {
        self.polls.borrow().len()
    }

    fn programs(&self) -> usize {
        self.programs.borrow().len()
    }

    /// Answers the only poll.
    fn answer(&self, answer: Answer, cx: &mut TestAppContext) {
        let poll = self.polls.borrow_mut().pop_front().expect("no poll");
        assert_eq!(self.polls(), 0, "one at a time");
        let _ = poll.answer.send(answer);
        cx.run_until_parked();
    }

    fn find(&self, tmux: &Tmux, cx: &mut TestAppContext) {
        let mark = self.polls.borrow().front().expect("no poll").mark.clone();
        self.answer(Ok(tmux.output(&mark)), cx);
    }
}

/// The mark of this call: `MRX` and 16 digits.
#[allow(dead_code)]
fn mark_in(script: &str) -> String {
    let start = script.find("MRX").expect("no mark");
    script[start..start + 19].to_owned()
}

/// What runs on the server.
#[derive(Clone)]
struct Tmux {
    /// The number and the name of each session.
    sessions: Vec<(u32, String)>,
    /// When tmux was started.
    start: u64,
    destroy_unattached: &'static str,
    exit_unattached: &'static str,
}

impl Tmux {
    fn new(sessions: &[(u32, &str)]) -> Self {
        let owned = |(id, name): &(u32, &str)| (*id, (*name).to_owned());
        Self {
            sessions: sessions.iter().map(owned).collect(),
            start: 1_798_300_000,
            destroy_unattached: "off",
            exit_unattached: "off",
        }
    }

    fn output(&self, n: &str) -> ExecOutput {
        let (start, destroy) = (self.start, self.destroy_unattached);
        let panes = self.sessions.iter().map(|(id, name)| {
            format!(
                "{n}<812{n}{start}{n}${id}{n}1798300100{n}0{n}@{id}{n}%{id}{n}{destroy}{n}{name}{n}>\n"
            )
        });
        let panes: String = panes.collect();
        let exit = self.exit_unattached;
        let (status, error) = match self.sessions.is_empty() {
            true => (1, "no server running on /tmp/tmux-1000/default\n"),
            false => (0, ""),
        };
        let stdout = format!(
            "{n}BEGIN\n{n}Vtmux 3.4\n{panes}{n}P{status}\n{n}C{status}\n{n}X{exit}\n{n}END\n"
        );
        let stderr = format!("{n}P\n{error}{n}C\n{error}{n}X\n");
        ExecOutput {
            stdout: stdout.into(),
            stderr: stderr.into(),
            status: Some(0),
        }
    }
}

/// The session with the number 3.
fn billing(port: u16) -> SavedSession {
    SavedSession {
        pid: 812,
        start: 1_798_300_000,
        id: 3,
        created: 1_798_300_100,
        name: "billing".into(),
        host: "127.0.0.1".into(),
        port,
        user: "admin".into(),
    }
}

impl Fixture {
    /// As a double click on the session in the tree.
    fn open_session(&self, server: NodeId, session: SavedSession, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| {
            main.open_session(server, session, window, cx);
        });
        self.frame(cx);
    }

    /// The connection of the tab goes, and this one takes its place.
    fn wire(&self, index: usize, cx: &mut TestAppContext) -> Wire {
        let wire = Wire::default();
        self.update(cx, |main, _, cx| {
            let tab = main.tabs.iter_mut().nth(index).unwrap();
            // What the real connection still says does not count.
            tab.events = None;
            tab.attach(Some(Rc::new(wire.clone())), cx);
        });
        wire
    }
}

/// A server and a tab that connects to its session.
async fn opened(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.open_session(id, billing(port), cx);
    let wire = fixture.wire(0, cx);
    (fixture, id, server, wire)
}

/// The same, up to the running client.
async fn shown(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let (fixture, id, server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.state(0, cx), "connected");
    (fixture, id, server, wire)
}

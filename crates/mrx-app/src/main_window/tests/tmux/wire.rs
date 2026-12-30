//! A connection without a server.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use mrx_ssh::{ExecError, ExecLimits, ExecOutput, Program, PtySize};

use super::super::*;
use super::agent_host::{is_change, is_search};
use super::{Tmux, mark_in};
use crate::terminal_view::Remote;

pub type Answer = Result<ExecOutput, ExecError>;

/// Takes the place of a connection and keeps what it is told to do.
#[derive(Clone, Default)]
pub struct Wire {
    sent: Rc<RefCell<Vec<u8>>>,
    pub polls: Rc<RefCell<VecDeque<Poll>>>,
    pub programs: Rc<RefCell<Vec<String>>>,
    /// How many shells were wanted that the session ends with.
    pub shells: Rc<Cell<usize>>,
    pub closed: Rc<Cell<bool>>,
}

/// Somebody wants to know the sessions, or to end one.
pub struct Poll {
    pub mark: String,
    pub script: String,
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
        let script = String::from_utf8(stdin).unwrap();
        let expected = match (is_search(&script), is_change(&script)) {
            (true, _) => (30, mrx_agent_setup::find::MAX_ANSWER),
            (_, true) => (60, 1024 * 1024),
            _ => (10, 1024 * 1024),
        };
        assert_eq!((limits.time.as_secs(), limits.bytes), expected);
        let mark = mark_in(&script);
        let (answer, receiver) = oneshot::channel();
        self.polls.borrow_mut().push_back(Poll {
            mark,
            script,
            answer,
        });
        receiver
    }

    fn start(&self, program: Program) {
        match program {
            Program::Command(command) => self.programs.borrow_mut().push(command),
            Program::LastShell => self.shells.set(self.shells.get() + 1),
            Program::Shell => panic!("nobody ends this session"),
        }
    }
}

impl Wire {
    pub fn sent(&self) -> String {
        String::from_utf8(self.sent.take()).unwrap()
    }

    pub fn polls(&self) -> usize {
        self.polls.borrow().len()
    }

    pub fn programs(&self) -> usize {
        self.programs.borrow().len()
    }

    /// Answers the first one. Another one can come at once.
    pub fn answer_next(&self, answer: Answer, cx: &mut TestAppContext) {
        let poll = self.polls.borrow_mut().pop_front().expect("no poll");
        let _ = poll.answer.send(answer);
        cx.run_until_parked();
    }

    /// Answers the only poll.
    pub fn answer(&self, answer: Answer, cx: &mut TestAppContext) {
        let poll = self.polls.borrow_mut().pop_front().expect("no poll");
        assert_eq!(self.polls(), 0, "one at a time");
        let _ = poll.answer.send(answer);
        cx.run_until_parked();
    }

    pub fn find(&self, tmux: &Tmux, cx: &mut TestAppContext) {
        let mark = self.polls.borrow().front().expect("no poll").mark.clone();
        self.answer(Ok(tmux.output(&mark)), cx);
    }

    /// The scripts that would create a session, of those that wait for an answer.
    pub fn creations(&self) -> Vec<String> {
        let polls = self.polls.borrow();
        let scripts = polls.iter().map(|poll| poll.script.clone());
        scripts
            .filter(|script| script.contains("new-session"))
            .collect()
    }

    pub fn say(&self, say: &dyn Fn(&str) -> Answer, cx: &mut TestAppContext) {
        let mark = self
            .polls
            .borrow()
            .front()
            .expect("no command")
            .mark
            .clone();
        self.answer(say(&mark), cx);
        // A window that comes by itself looks first whether somebody types.
        cx.executor().advance_clock(QUESTION_TICK);
        cx.run_until_parked();
    }
}

//! The session of a terminal. It can end while its output stays, and another one can take its
//! place.

use std::rc::Rc;

use gpui_kit::{Context, EventEmitter, KeyDownEvent};
use mrx_local::LocalHandle;
use mrx_ssh::{ExecError, ExecLimits, ExecOutput, Program, PtySize, SessionHandle};
use tokio::sync::oneshot;

use super::TerminalView;
use super::mouse::Mouse;
use crate::double_click::Shown;

/// The end of the input for a shell, in any layout.
const CTRL_D: &[u8] = b"\x04";

/// What the window needs of a session.
pub trait Remote {
    fn send(&self, bytes: Vec<u8>);
    fn resize(&self, size: PtySize);
    /// Ends the session. Dropping it would leave it running.
    fn close(&self);

    /// Runs a command next to the terminal. Only a connection to a server can do it.
    fn exec(
        &self,
        _command: &'static str,
        _stdin: Vec<u8>,
        _limits: ExecLimits,
    ) -> oneshot::Receiver<Result<ExecOutput, ExecError>> {
        // Without a sender: nothing has run.
        oneshot::channel().1
    }

    /// Runs a program in the terminal of a connection that has none.
    fn start(&self, _program: Program) {}
}

impl Remote for SessionHandle {
    fn send(&self, bytes: Vec<u8>) {
        self.send(bytes);
    }

    fn resize(&self, size: PtySize) {
        self.resize(size);
    }

    fn close(&self) {
        self.close();
    }

    fn exec(
        &self,
        command: &'static str,
        stdin: Vec<u8>,
        limits: ExecLimits,
    ) -> oneshot::Receiver<Result<ExecOutput, ExecError>> {
        self.exec(command, stdin, limits)
    }

    fn start(&self, program: Program) {
        self.start(program);
    }
}

impl Remote for LocalHandle {
    fn send(&self, bytes: Vec<u8>) {
        self.send(bytes);
    }

    fn resize(&self, size: PtySize) {
        self.resize(size.cols, size.rows);
    }

    fn close(&self) {
        self.close();
    }
}

/// The user has pressed Enter in a terminal without a session.
pub struct Reconnect;

impl EventEmitter<Reconnect> for TerminalView {}

/// The user has pressed Ctrl+D in a terminal without a session.
pub struct Leave;

impl EventEmitter<Leave> for TerminalView {}

/// The session has got input of a person: keys, text or a paste, and not the mouse.
pub struct Typed;

impl EventEmitter<Typed> for TerminalView {}

impl TerminalView {
    /// The size goes to this session from now on, and the input after `take_input`. None: it has
    /// ended.
    pub fn attach(&mut self, session: Option<Rc<dyn Remote>>, cx: &mut Context<Self>) {
        if session.is_none() {
            // The program that has asked for the mouse is gone.
            self.mouse = Mouse::default();
            self.preedit.clear();
            self.ended = Shown::now();
        }
        self.session = session;
        self.takes_input = false;
        cx.notify();
    }

    /// The shell has started.
    pub fn take_input(&mut self) {
        self.takes_input = true;
    }

    /// `false`: nobody takes it.
    pub(super) fn transmit(&self, bytes: Vec<u8>) -> bool {
        let session = self.session.as_ref().filter(|_| self.takes_input);
        if let Some(session) = session {
            self.inputs.note(&bytes);
            session.send(bytes);
        }
        session.is_some()
    }

    /// `bytes` is what a program would get. Not the key that was meant for it a moment ago, nor
    /// one that is still held.
    pub(super) fn on_key_without_session(
        &self,
        event: &KeyDownEvent,
        bytes: &[u8],
        cx: &mut Context<Self>,
    ) {
        if event.is_held || self.ended.is_too_fresh() {
            return;
        }
        let key = &event.keystroke;
        if key.key == "enter" && !key.modifiers.modified() {
            cx.emit(Reconnect);
        } else if bytes == CTRL_D {
            cx.emit(Leave);
        }
    }
}

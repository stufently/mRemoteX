//! The connection only for the list of the sessions: one for each server, and only with what is
//! saved.

use gpui_kit::{Context, Window};
use mrx_core::NodeId;
use mrx_ssh::{AuthMethod, Begin, ConnectRequest, SessionEvent, spawn_session};
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::mpsc;

use crate::login_target::Target;
use crate::logins::{Verdict, Who};
use crate::main_window::MainWindow;
use crate::main_window::connect::{pty_size, request_for};
use crate::main_window::listen::listen;
use crate::settings;
use crate::tmux::{OwnLine, Silent};

impl MainWindow {
    pub(super) fn open_own(&mut self, server: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        self.note_refusals(cx);
        let line = self.own_line(server, window, cx);
        let Some(sessions) = self.stage.sessions().cloned() else {
            return;
        };
        sessions.update(cx, |sessions, cx| match line {
            Some(line) => sessions.put_own(server, line),
            None => sessions.own_over(server, None, cx),
        });
        self.sync_sessions(cx);
    }

    fn own_line(
        &mut self,
        server: NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<OwnLine> {
        let request = self.own_request(server, cx)?;
        let keys = self.stage.keys()?.clone();
        let document = &self.stage.workspace()?.read(cx).document;
        let verdict = Verdict::default();
        let refusals = &mut self.logins.refusals;
        let number = refusals.start_own(server, document, verdict.clone());
        let (events, said) = mpsc::unbounded_channel();
        let silent = Silent { events, verdict };
        let prompt = Arc::new(silent.clone());
        let sink = Box::new(silent);
        let session = spawn_session(&self.runtime, request, keys, prompt.clone(), prompt, sink);
        let tell = move |main: &mut Self, number, event, _: &mut Window, cx: &mut Context<Self>| {
            main.on_own_event(server, number, event, cx);
        };
        Some(OwnLine {
            number,
            remote: Rc::new(session),
            _events: listen(said, number, tell, window, cx),
        })
    }

    /// None: without a person there is no way in.
    fn own_request(&self, server: NodeId, cx: &Context<Self>) -> Option<ConnectRequest> {
        let document = &self.stage.workspace()?.read(cx).document;
        let account = Target::of(document, server)?.account();
        let mut request = request_for(document, server, pty_size(self.grid)).ok()?;
        let is_known = match &request.auth {
            AuthMethod::Password(saved) => {
                saved.is_some() && self.logins.refusals.may_send_saved(&account, document)
            }
            // A passphrase stays on this computer.
            AuthMethod::KeyFiles { .. } => true,
        };
        request.begin = Begin::Wait;
        request.timeouts.tcp = settings::connect_limit(cx);
        is_known.then_some(request)
    }

    pub(in crate::main_window) fn on_own_event(
        &mut self,
        server: NodeId,
        number: u64,
        event: Option<SessionEvent>,
        cx: &mut Context<Self>,
    ) {
        let is_ready = match event {
            Some(SessionEvent::LoggedIn) => {
                self.logins.refusals.queue.logged_in(Who::Own(number));
                true
            }
            Some(SessionEvent::Failed(_) | SessionEvent::Closed { .. }) | None => false,
            Some(_) => return,
        };
        if let Some(sessions) = self.stage.sessions().cloned() {
            sessions.update(cx, |sessions, cx| match is_ready {
                true => sessions.own_ready(server, number, cx),
                false => sessions.own_over(server, Some(number), cx),
            });
            self.sync_sessions(cx);
        }
    }
}

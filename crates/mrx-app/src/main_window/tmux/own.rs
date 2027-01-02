//! The connection only for the list of the sessions: one for each server, and only with what is
//! saved.

use gpui_kit::{Context, Window};
use mrx_core::{Account, NodeId};
use mrx_ssh::{AuthMethod, Begin, ConnectRequest, SessionEvent, SshError, spawn_session};
use mrx_tmux::retry::Failure;
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::mpsc;

use super::again::is_loss;
use crate::login_target::Target;
use crate::logins::Who;
use crate::main_window::MainWindow;
use crate::main_window::connect::{pty_size, request_for};
use crate::main_window::listen::listen;
use crate::settings;
use crate::tmux::{OwnEnd, OwnLine, Silent};

impl MainWindow {
    pub(super) fn open_own(&mut self, server: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        self.note_refusals(cx);
        let wanted = self.own_request(server, cx);
        let refusals = &mut self.logins.refusals;
        let number = wanted.map(|(account, _)| refusals.want_own(server, account));
        let Some(sessions) = self.stage.sessions().cloned() else {
            return;
        };
        sessions.update(cx, |sessions, cx| match number {
            Some(number) => sessions.own_waits(server, number),
            None => sessions.own_over(server, None, OwnEnd::NeedsPerson, cx),
        });
        self.sync_sessions(window, cx);
    }

    /// Its turn has come. `false`: by now there is no way in, or nobody needs it.
    pub(super) fn start_own(
        &mut self,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let server = self.logins.refusals.server_of_own(number);
        let Some((server, sessions)) = server.zip(self.stage.sessions().cloned()) else {
            return false;
        };
        let line = self.own_line(server, number, window, cx);
        let has_begun = line.is_some();
        sessions.update(cx, |sessions, cx| match line {
            Some(line) => sessions.put_own(server, line),
            None => sessions.own_over(server, Some(number), OwnEnd::NeedsPerson, cx),
        });
        has_begun
    }

    fn own_line(
        &mut self,
        server: NodeId,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<OwnLine> {
        let document = &self.stage.workspace()?.read(cx).document;
        let verdict = self.logins.refusals.verdict_for(server, document);
        let (_, request) = self.own_request(server, cx)?;
        let keys = self.stage.keys()?.clone();
        let refusals = &mut self.logins.refusals;
        refusals.started(Who::Own(number), server, document, verdict.clone());
        let (events, said) = mpsc::unbounded_channel();
        let silent = Silent { events, verdict };
        let prompt = Arc::new(silent.clone());
        let sink = Box::new(silent);
        #[cfg(test)]
        crate::started::note(request.port);
        let session = spawn_session(&self.runtime, request, keys, prompt.clone(), prompt, sink);
        let tell =
            move |main: &mut Self, number, event, window: &mut Window, cx: &mut Context<Self>| {
                main.on_own_event(server, number, event, window, cx);
            };
        Some(OwnLine {
            number,
            remote: Rc::new(session),
            _events: listen(said, number, tell, window, cx),
        })
    }

    /// None: without a person there is no way in.
    fn own_request(&self, server: NodeId, cx: &Context<Self>) -> Option<(Account, ConnectRequest)> {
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
        is_known.then_some((account, request))
    }

    pub(in crate::main_window) fn on_own_event(
        &mut self,
        server: NodeId,
        number: u64,
        event: Option<SessionEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.note_refusals(cx);
        let refusals = &mut self.logins.refusals;
        // What needs an answer is no failure for the tabs: they can ask.
        if let Some(SessionEvent::Failed(SshError::AuthFailed | SshError::HostKeyChanged { .. })) =
            &event
        {
            refusals.failed(Who::Own(number), Failure::Login);
        }
        let end = match &event {
            Some(SessionEvent::Failed(error)) if !is_loss(error) => OwnEnd::NeedsPerson,
            None => OwnEnd::NeedsPerson,
            Some(_) => OwnEnd::Dropped,
        };
        let is_ready = match event {
            Some(SessionEvent::LoggedIn) => {
                refusals.queue.logged_in(Who::Own(number));
                true
            }
            Some(SessionEvent::Failed(_) | SessionEvent::Closed { .. }) | None => false,
            Some(_) => return,
        };
        if let Some(sessions) = self.stage.sessions().cloned() {
            sessions.update(cx, |sessions, cx| match is_ready {
                true => sessions.own_ready(server, number, cx),
                false => sessions.own_over(server, Some(number), end, cx),
            });
            self.sync_sessions(window, cx);
        }
    }
}

//! One tab: a session, its terminal and what has become of them.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, SharedString, Task};
use mrx_ssh::{
    ConnectRequest, HostId, HostKeyPrompt, HostKeyStore, NoLogin, SessionEvent, SessionHandle,
    SshError, spawn_session,
};
use mrx_term::{GridSize, TerminalModel};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::load_test::{CountingSink, Traffic};
use crate::tabs::tab_title;
use crate::terminal_view::{SharedTerminal, TerminalView, ViewSink};
use crate::{settings, strings};

pub enum TabState {
    Connecting,
    Connected,
    /// The session is over, for this reason. The last output stays.
    Ended(SharedString),
}

pub struct SessionTab {
    pub id: u64,
    pub host: HostId,
    pub title: SharedString,
    pub state: TabState,
    /// The trusted fingerprint and the one of the server, if the key was refused.
    pub changed_key: Option<(String, String)>,
    pub view: Entity<TerminalView>,
    pub traffic: Arc<Traffic>,
    /// Passes the events of the session to the window.
    pub events: Option<Task<()>>,
    shared: Arc<SharedTerminal>,
    session: SessionHandle,
}

impl SessionTab {
    /// Starts a session. The receiver gets its events.
    pub fn open(
        id: u64,
        request: ConnectRequest,
        runtime: &Handle,
        keys: Arc<HostKeyStore>,
        prompt: Arc<dyn HostKeyPrompt>,
        cx: &mut App,
    ) -> (Self, mpsc::UnboundedReceiver<SessionEvent>) {
        let host = HostId::new(&request.host, request.port);
        let size = GridSize::new(request.size.cols, request.size.rows);
        let scrollback = settings::current(cx).scrollback as usize;
        let shared = SharedTerminal::new(TerminalModel::new(size, scrollback));
        let (view, events) = ViewSink::new(shared.clone());
        let traffic = Arc::new(Traffic::default());
        let sink = Box::new(CountingSink {
            view,
            traffic: traffic.clone(),
        });
        // There is no window for the questions of a login yet.
        let login = Arc::new(NoLogin);
        let session = spawn_session(runtime, request, keys, prompt, login, sink);
        let tab = Self {
            id,
            title: tab_title(host.host()).unwrap_or_default().into(),
            host,
            state: TabState::Connecting,
            changed_key: None,
            view: cx.new(|cx| TerminalView::new(shared.clone(), session.clone(), cx)),
            traffic,
            events: None,
            shared,
            session,
        };
        (tab, events)
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.state, TabState::Connected)
    }

    pub fn is_over(&self) -> bool {
        matches!(self.state, TabState::Ended(_))
    }

    /// The session has gone. Normally it has said why.
    pub fn on_silence(&mut self) {
        if !self.is_over() {
            self.state = TabState::Ended(strings::SESSION_BROKE.into());
        }
    }

    pub fn send(&self, command: &str) {
        self.session.send(command.as_bytes().to_vec());
    }

    /// As if the server had sent this.
    #[cfg(test)]
    pub fn show(&self, text: &str) {
        self.shared.model.lock().feed(text.as_bytes());
    }

    /// Scrollback and size of the terminal.
    pub fn measure(&self) -> (usize, GridSize) {
        let model = self.shared.model.lock();
        (model.history_len(), model.size())
    }

    /// Takes over the title that the server has set.
    pub fn update_title(&mut self) {
        let title = {
            let model = self.shared.model.lock();
            model.title().and_then(tab_title)
        };
        let title = title.or_else(|| tab_title(self.host.host()));
        self.title = title.unwrap_or_default().into();
    }

    /// Notes what has happened. Gives the old and the new fingerprint if the
    /// server has another key than before.
    pub fn on_event(&mut self, event: SessionEvent) -> Option<(String, String)> {
        let (reason, changed) = match event {
            SessionEvent::Connected => {
                self.state = TabState::Connected;
                return None;
            }
            SessionEvent::Closed {
                exit_status: None | Some(0),
            } => (strings::CONNECTION_CLOSED.to_owned(), None),
            SessionEvent::Closed {
                exit_status: Some(status),
            } => (strings::shell_exited(status), None),
            SessionEvent::Failed(error) => {
                let reason = strings::session_failed(&error);
                let changed = match error {
                    SshError::HostKeyChanged { old, new } => Some((old, new)),
                    _ => None,
                };
                (reason, changed)
            }
        };
        self.state = TabState::Ended(reason.into());
        self.changed_key.clone_from(&changed);
        changed
    }
}

impl Drop for SessionTab {
    /// Dropping the handle alone would leave the session running.
    fn drop(&mut self) {
        self.session.close();
    }
}

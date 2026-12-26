//! One tab: a terminal, its session and what has become of it. The terminal stays when the
//! session ends, and the next session goes on under its output.

mod events;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, SharedString, Task};
use mrx_core::SavedTab;
use mrx_ssh::{ConnectRequest, HostId, HostKeyPrompt, HostKeyStore, SessionEvent, spawn_session};
use mrx_term::{GridSize, TerminalModel};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::load_test::{CountingSink, Traffic};
use crate::logins::TabPrompt;
use crate::tabs::tab_title;
use crate::terminal_view::{Remote, SharedTerminal, TerminalView, ViewSink};
use crate::{settings, strings};

pub enum TabState {
    /// It was open at the end of the last start. Nothing connects before the user wants it.
    Waiting,
    Connecting,
    Connected,
    /// The session is over, for this reason. The last output stays.
    Ended(SharedString),
}

/// What a tab is for.
pub struct Origin {
    pub saved: SavedTab,
    /// The name in the tree, or the host.
    pub name: String,
    pub host: HostId,
}

/// A login that is on its way.
pub struct Login {
    pub prompt: Arc<TabPrompt>,
    /// Typed into the shell when there is one.
    pub command: Option<String>,
    /// The user wants a quick connection in the tree.
    pub to_tree: bool,
}

pub struct SessionTab {
    pub id: u64,
    pub origin: Origin,
    /// The key file of a quick connection, for the next time. Nobody saves it.
    pub key_file: Option<PathBuf>,
    pub title: SharedString,
    pub state: TabState,
    /// The trusted fingerprint and the one of the server, if the key was refused.
    pub changed_key: Option<(String, String)>,
    pub view: Entity<TerminalView>,
    pub traffic: Arc<Traffic>,
    /// Passes the events of the session to the window.
    pub events: Option<Task<()>>,
    /// Until the shell starts.
    pub login: Option<Login>,
    shared: Arc<SharedTerminal>,
    session: Option<Rc<dyn Remote>>,
}

impl SessionTab {
    /// Without a connection.
    pub fn new(id: u64, origin: Origin, size: GridSize, cx: &mut App) -> Self {
        let scrollback = settings::current(cx).scrollback as usize;
        let shared = SharedTerminal::new(TerminalModel::new(size, scrollback));
        Self {
            id,
            title: tab_title(&origin.name).unwrap_or_default().into(),
            origin,
            key_file: None,
            state: TabState::Waiting,
            changed_key: None,
            view: cx.new(|cx| TerminalView::new(shared.clone(), cx)),
            traffic: Arc::default(),
            events: None,
            login: None,
            shared,
            session: None,
        }
    }

    /// The terminal says how to begin.
    pub fn wait(&self) {
        self.shared.write_line(strings::WAITING_LINE);
    }

    /// Starts a session in the place of the last one. The receiver gets its events.
    pub fn connect(
        &mut self,
        request: ConnectRequest,
        login: Login,
        runtime: &Handle,
        keys: Arc<HostKeyStore>,
        prompt: Arc<dyn HostKeyPrompt>,
        cx: &mut App,
    ) -> mpsc::UnboundedReceiver<SessionEvent> {
        // The task of the last session first: its events are not about this one.
        self.events = None;
        self.origin.host = HostId::new(&request.host, request.port);
        self.changed_key = None;
        self.state = TabState::Connecting;
        self.shared.new_line();
        self.shared.model.lock().forget_title();
        self.update_title();
        let (view, events) = ViewSink::new(self.shared.clone());
        let sink = Box::new(CountingSink {
            view,
            traffic: self.traffic.clone(),
        });
        let asks = login.prompt.clone();
        self.login = Some(login);
        let session = spawn_session(runtime, request, keys, prompt, asks, sink);
        self.attach(Some(Rc::new(session)), cx);
        events
    }

    /// The old session ends.
    pub fn attach(&mut self, session: Option<Rc<dyn Remote>>, cx: &mut App) {
        let old = std::mem::replace(&mut self.session, session.clone());
        if let Some(old) = old {
            old.close();
        }
        self.view.update(cx, |view, cx| view.attach(session, cx));
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.state, TabState::Connected)
    }

    pub fn is_over(&self) -> bool {
        matches!(self.state, TabState::Ended(_))
    }

    /// There is no session, so a new one can start.
    pub fn can_connect(&self) -> bool {
        matches!(self.state, TabState::Waiting | TabState::Ended(_))
    }

    /// Types a command. Before there is a shell nothing goes out.
    pub fn send(&self, command: &str) {
        if let Some(session) = self.session.as_ref().filter(|_| self.is_connected()) {
            session.send(command.as_bytes().to_vec());
        }
    }

    /// As if the server had sent this.
    #[cfg(test)]
    pub fn show(&self, text: &str) {
        self.shared.model.lock().feed(text.as_bytes());
    }

    /// Everything on the screen that is not empty.
    #[cfg(test)]
    pub fn lines(&self) -> Vec<String> {
        let screen = self.shared.model.lock().screen();
        let rows = 0..self.measure().1.rows;
        let lines = rows.map(|row| screen.line_text(row).trim_end().to_owned());
        lines.filter(|line| !line.is_empty()).collect()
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
        let title = title.or_else(|| tab_title(&self.origin.name));
        self.title = title.unwrap_or_default().into();
    }
}

impl Drop for SessionTab {
    /// Dropping the handle alone would leave the session running.
    fn drop(&mut self) {
        if let Some(session) = &self.session {
            session.close();
        }
    }
}

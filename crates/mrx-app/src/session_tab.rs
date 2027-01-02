//! One tab: a terminal, its session and what has become of it. The terminal stays when the
//! session ends, and the next session goes on under its output.

mod agent;
mod copying;
mod events;
mod kinds;
mod local;
mod state;
#[cfg(test)]
mod test_screen;
mod title;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, SharedString, Task};
use mrx_agent::Raw;
use mrx_core::{Account, Agent};
use mrx_ssh::{
    Begin, ConnectRequest, HostId, HostKeyPrompt, HostKeyStore, SessionEvent, SessionSink,
    spawn_session,
};
use mrx_term::{GridSize, TerminalModel};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::clipboard::from_server::FromServer;
use crate::load_test::{CountingSink, Traffic};
use crate::tabs::tab_title;
use crate::terminal_view::{Remote, SharedTerminal, TerminalView, ViewSink};
use crate::tmux::{Choosing, ClientSink, TmuxTab};
use crate::{settings, strings};

pub use kinds::{Login, Origin, TabState};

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
    /// The number of the last connection or local shell. What a former one still says does not count.
    pub attempt: u64,
    /// Where it has logged in, or tried to.
    pub account: Option<Account>,
    /// None: this tab is for something else than a session of tmux.
    pub tmux: Option<TmuxTab>,
    /// Until the user has chosen what this connection is for.
    pub choosing: Option<Choosing>,
    pub from_server: FromServer,
    pub search: Option<Entity<crate::search_bar::SearchBar>>,
    pub picture: crate::picture::Pasted,
    /// What it has said last, see `agent`.
    agent: Option<(Agent, Raw)>,
    /// Passes the reports of the agent to the window.
    pub agent_news: Option<Task<()>>,
    /// Typed when the shell of this connection starts.
    pub command: Option<String>,
    /// The program of a local shell. Windows makes it the title.
    program: Option<String>,
    shared: Arc<SharedTerminal>,
    session: Option<Rc<dyn Remote>>,
}

impl SessionTab {
    /// Without a connection.
    pub fn new(id: u64, origin: Origin, size: GridSize, cx: &mut App) -> Self {
        let scrollback = settings::current(cx).scrollback as usize;
        let offers = agent::offers(&origin.saved);
        let shared = SharedTerminal::new(TerminalModel::new(size, scrollback, offers));
        Self {
            id,
            title: tab_title(&origin.name).unwrap_or_default().into(),
            tmux: TmuxTab::of(&origin.saved),
            origin,
            key_file: None,
            state: TabState::Waiting,
            changed_key: None,
            view: cx.new(|cx| TerminalView::new(shared.clone(), cx)),
            traffic: Arc::default(),
            events: None,
            login: None,
            attempt: 0,
            account: None,
            choosing: None,
            from_server: FromServer::default(),
            search: None,
            picture: Default::default(),
            agent: None,
            agent_news: None,
            command: None,
            program: None,
            shared,
            session: None,
        }
    }

    /// The terminal says how to begin. A local shell begins by itself.
    pub fn wait(&self) {
        if !self.is_local() {
            self.shared.write_line(strings::WAITING_LINE);
        }
    }

    /// Starts a session in the place of the last one. The receiver gets its events.
    pub fn connect(
        &mut self,
        request: ConnectRequest,
        mut login: Login,
        runtime: &Handle,
        keys: Arc<HostKeyStore>,
        prompt: Arc<dyn HostKeyPrompt>,
        cx: &mut App,
    ) -> mpsc::UnboundedReceiver<SessionEvent> {
        // The task of the last session first: its events are not about this one.
        self.events = None;
        self.begin();
        self.origin.host = Some(HostId::new(&request.host, request.port));
        self.account = Some(Account {
            host: request.host.clone(),
            port: request.port,
            user: request.user.clone(),
        });
        self.changed_key = None;
        self.forget_copied();
        self.state = TabState::Connecting;
        match self.tmux {
            // It draws on the whole screen.
            Some(_) => self.shared.new_screen(),
            None => self.shared.new_line(),
        }
        self.update_title();
        let (view, events) = ViewSink::new(self.shared.clone());
        let traffic = self.traffic.clone();
        let inner = CountingSink { view, traffic };
        self.command = login.command.take();
        let chooses = self.tmux.is_none() && request.begin == Begin::Wait;
        self.choosing = chooses.then(Choosing::default);
        let client = match (&mut self.tmux, &self.choosing) {
            (Some(tmux), _) => Some(tmux.begin()),
            (None, Some(choosing)) => Some(choosing.client.clone()),
            (None, None) => None,
        };
        let sink: Box<dyn SessionSink> = match client {
            Some(client) => Box::new(ClientSink { inner, client }),
            None => Box::new(inner),
        };
        let asks = login.prompt.clone();
        self.login = Some(login);
        #[cfg(test)]
        crate::started::note(request.port);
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

    pub fn remote(&self) -> Option<&Rc<dyn Remote>> {
        self.session.as_ref()
    }

    /// Types a command. Before there is a shell nothing goes out.
    pub fn send(&self, command: &str) {
        if let Some(session) = self.session.as_ref().filter(|_| self.is_connected()) {
            session.send(command.as_bytes().to_vec());
        }
    }

    /// Scrollback and size of the terminal.
    pub fn measure(&self) -> (usize, GridSize) {
        let model = self.shared.model.lock();
        (model.history_len(), model.size())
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

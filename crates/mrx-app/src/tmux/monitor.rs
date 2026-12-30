//! Which sessions the servers have. `Watch` says when to ask and over which connection; this
//! asks, and keeps the answers for the tree.

mod asking;
mod ending;
mod own;
mod running;
mod server;
mod shown;
mod stake;
mod switching;

use std::collections::BTreeMap;

use gpui_kit::{Context, EventEmitter};
use mrx_core::{Account, NodeId, SavedSession};
use mrx_tmux::SessionKey;
use mrx_tmux::poll::{Found, Session};
use mrx_tmux::watch::{Next, Rows};

use super::Unknown;
pub use ending::Ending;
pub use own::OwnEnd;
pub use running::Printed;
use server::Server;
pub use server::{Conn, Line, Now};
pub use shown::State;
pub use stake::AtStake;

/// What the window has to do.
pub enum SessionsEvent {
    /// All tabs of the server are busy. Answer with `own_waits` and `put_own`, or `own_over`.
    OpenOwn(NodeId),
    /// The server has answered.
    Found(NodeId, Found),
}

/// Only servers that had a tab from the tree since the start.
#[derive(Default)]
pub struct Sessions {
    servers: BTreeMap<NodeId, Server>,
}

impl EventEmitter<SessionsEvent> for Sessions {}

static NO_ROWS: Rows = Rows::None;

impl Sessions {
    pub fn rows(&self, server: NodeId) -> &Rows {
        let server = self.servers.get(&server);
        server.map_or(&NO_ROWS, |server| &server.shown.rows)
    }

    pub fn state(&self, server: NodeId, key: &SessionKey) -> Option<State> {
        self.servers.get(&server)?.shown.state(key)
    }

    /// Why there are no sessions, if that does not change soon.
    pub fn why(&self, server: NodeId) -> Option<Unknown> {
        self.servers.get(&server)?.shown.why
    }

    /// Whether tmux ends as soon as no window shows a session, by its last answer.
    pub fn ends_unattached(&self, server: NodeId) -> bool {
        let server = self.servers.get(&server);
        server.is_some_and(|server| server.ends_unattached)
    }

    pub fn servers(&self) -> impl Iterator<Item = NodeId> {
        self.servers.keys().copied()
    }

    /// The login that has found the sessions.
    pub fn account(&self, server: NodeId) -> Option<&Account> {
        Some(&self.servers.get(&server)?.account)
    }

    /// As a tab needs it. None: it is not in the tree any more.
    pub fn saved(&self, server: NodeId, key: &SessionKey) -> Option<SavedSession> {
        let account = self.account(server)?.clone();
        let sessions = known_sessions(self.rows(server));
        let session = sessions.iter().find(|session| session.key == *key)?;
        Some(super::saved(key, session.name.clone(), account))
    }

    /// Call it after each change of the tabs and of the document. A server that is not among
    /// them, or has another account now, is forgotten: its sessions were those of another login.
    pub fn sync(&mut self, now: Vec<Now>, cx: &mut Context<Self>) {
        let before = self.servers.len();
        self.servers.retain(|id, server| {
            let mut now = now.iter();
            let stays = now.any(|now| now.server == *id && now.account == server.account);
            if !stays {
                server.drop_jobs();
                server.drop_runs();
            }
            stays
        });
        if self.servers.len() != before {
            cx.notify();
        }
        for now in now {
            if now.tabs.is_empty() && !self.servers.contains_key(&now.server) {
                continue;
            }
            let id = now.server;
            let server = self.servers.entry(id);
            let server = server.or_insert_with(|| Server::new(now.account));
            server.sync(now.tabs, now.open);
            self.go_on(id, cx);
        }
    }

    fn command_is_over(&mut self, id: NodeId, cx: &mut Context<Self>) {
        if let Some(server) = self.servers.get_mut(&id) {
            server.command = None;
            self.go_on(id, cx);
        }
    }

    /// Does what this server needs next, and tells if it looks different now.
    fn go_on(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        server.timer = None;
        // One command at a time: a server may give no more than one channel.
        if server.command.is_some() {
        } else if let Some((conn, switch)) = server.next_switch() {
            self.switch_now(id, conn, switch, cx);
        } else if let Some(conn) = server.next_check() {
            self.ask(id, conn, cx);
        } else if let Some((conn, run)) = server.next_run() {
            self.run_now(id, conn, run, cx);
        } else {
            let now = cx.background_executor().now();
            match server.watch.next(now) {
                Next::Poll(conn) => self.ask(id, conn, cx),
                Next::At(then) => {
                    let timer = cx.background_executor().timer(then - now);
                    server.timer = Some(cx.spawn(async move |this, cx| {
                        timer.await;
                        let _ = this.update(cx, |this, cx| this.go_on(id, cx));
                    }));
                }
                Next::OpenOwn if server.may_have_own() => {
                    cx.emit(SessionsEvent::OpenOwn(id));
                }
                Next::OpenOwn => return self.go_on(id, cx),
                Next::Idle => {}
            }
        }
        if let Some(server) = self.servers.get_mut(&id)
            && server.look_again()
        {
            cx.notify();
        }
    }
}

/// All that are known, whether they can be asked for now or not.
pub fn known_sessions(rows: &Rows) -> &[Session] {
    match rows {
        Rows::None => &[],
        Rows::Live(sessions) | Rows::NoData(sessions) | Rows::Disconnected(sessions) => sessions,
    }
}

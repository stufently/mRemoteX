//! Which sessions the servers have. `Watch` says when to ask and over which connection; this
//! asks, and keeps the answers for the tree.

mod asking;
mod ending;
mod server;
mod shown;

use std::collections::BTreeMap;
#[cfg(test)]
use std::rc::Rc;

use gpui_kit::{Context, EventEmitter};
use mrx_core::{Account, NodeId, SavedSession};
use mrx_tmux::SessionKey;
use mrx_tmux::poll::{Found, Session};
use mrx_tmux::watch::{Next, Rows};

use super::Unknown;
use super::own::OwnLine;
#[cfg(test)]
use crate::terminal_view::Remote;
pub use ending::Ending;
use server::Server;
pub use server::{Conn, Line, Now};
pub use shown::State;

/// What the window has to do.
pub enum SessionsEvent {
    /// All tabs of the server are busy. Answer with `put_own` or `own_over`.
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

    /// Other clients than those of this program that show the session.
    pub fn others(&self, server: NodeId, key: &SessionKey) -> u32 {
        let server = self.servers.get(&server);
        let others = server.and_then(|server| server.shown.others.get(key));
        others.copied().unwrap_or(0)
    }

    /// Why there are no sessions, if that does not change soon.
    pub fn why(&self, server: NodeId) -> Option<Unknown> {
        self.servers.get(&server)?.shown.why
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
        Some(SavedSession {
            pid: key.server_pid,
            start: key.server_start,
            id: key.id,
            created: key.created,
            name: session.name.clone(),
            host: account.host,
            port: account.port,
            user: account.user,
        })
    }

    /// Call it after each change of the tabs and of the document. A server that is not among
    /// them, or has another account now, is forgotten: its sessions were those of another login.
    pub fn sync(&mut self, now: Vec<Now>, cx: &mut Context<Self>) {
        let before = self.servers.len();
        self.servers.retain(|id, server| {
            let mut now = now.iter();
            now.any(|now| now.server == *id && now.account == server.account)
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

    /// The connection that was asked for. It is closed if nobody needs it any more.
    pub fn put_own(&mut self, server: NodeId, line: OwnLine) {
        if let Some(server) = self.servers.get_mut(&server) {
            server.put_own(line);
        }
    }

    /// The login of the server's own connection has worked.
    pub fn own_ready(&mut self, id: NodeId, number: u64, cx: &mut Context<Self>) {
        if let Some(server) = self.servers.get_mut(&id) {
            server.own_ready(number);
            self.go_on(id, cx);
        }
    }

    /// It was not opened (None), or has ended.
    pub fn own_over(&mut self, id: NodeId, number: Option<u64>, cx: &mut Context<Self>) {
        if let Some(server) = self.servers.get_mut(&id)
            && server.own_number() == number
        {
            server.leave_own();
            self.go_on(id, cx);
        }
    }

    /// Another end for the connection of a test.
    #[cfg(test)]
    pub fn replace_own(&mut self, server: NodeId, remote: Rc<dyn Remote>) {
        let server = self.servers.get_mut(&server).expect("no server");
        let line = server.own_line().expect("no connection of its own");
        // What the real one still says does not count.
        line._events = gpui_kit::Task::ready(());
        std::mem::replace(&mut line.remote, remote).close();
    }

    pub fn own_number(&self, server: NodeId) -> Option<u64> {
        self.servers.get(&server)?.own_number()
    }

    /// Does what this server needs next, and tells if it looks different now.
    fn go_on(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        server.timer = None;
        // One command at a time: a server may give no more than one channel.
        if server.is_ending() {
        } else if let Some(job) = server.next_job() {
            self.end_now(id, job, cx);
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

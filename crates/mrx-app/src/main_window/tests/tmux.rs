//! Tabs with sessions of tmux, without a server: the test answers for tmux.

mod accounts;
mod again;
mod checking;
pub mod choosing;
mod choosing_again;
mod choosing_ends;
mod choosing_late;
mod choosing_shell;
mod codes;
mod creating;
mod creating_again;
mod creation_fails;
mod creation_unknown;
mod ending;
mod ending_again;
mod ending_all;
mod ends;
mod hidden;
mod listed;
mod losing;
mod new_session;
mod opening;
mod own;
mod own_again;
mod passwords;
mod polls;
mod pressing;
mod quiet;
mod refused;
mod rows;
mod same_names;
mod saved;
mod spoken;
mod starting;
mod state_line;
mod turns;
mod unanswered;
mod unasked;
mod unchanged;
mod windows;
pub mod wire;

use std::rc::Rc;

use mrx_core::{NodeId, SavedSession};
use mrx_ssh::{ExecError, ExecOutput};

use super::*;
use wire::{Answer, Wire};

/// The mark of this call: `MRX` and 16 digits.
pub fn mark_in(script: &str) -> String {
    let start = script.find("MRX").expect("no mark");
    script[start..start + 19].to_owned()
}

/// What runs on the server.
#[derive(Clone)]
pub struct Tmux {
    /// The number and the name of each session.
    sessions: Vec<(u32, String)>,
    /// When tmux was started.
    start: u64,
    destroy_unattached: &'static str,
    exit_unattached: &'static str,
    /// The process of each client and the number of its session.
    clients: Vec<(u32, u32)>,
    /// Of each session.
    windows: u32,
    /// When each session was.
    created: u64,
}

impl Tmux {
    pub fn new(sessions: &[(u32, &str)]) -> Self {
        let owned = |(id, name): &(u32, &str)| (*id, (*name).to_owned());
        Self {
            sessions: sessions.iter().map(owned).collect(),
            start: 1_798_300_000,
            destroy_unattached: "off",
            exit_unattached: "off",
            clients: Vec::new(),
            windows: 1,
            created: 1_798_300_100,
        }
    }

    pub fn output(&self, n: &str) -> ExecOutput {
        let (start, destroy) = (self.start, self.destroy_unattached);
        let created = self.created;
        let windows = self.sessions.iter().flat_map(|session| {
            let windows = 0..self.windows;
            windows.map(move |window| (session, session.0 * 100 + window))
        });
        let panes = windows.map(|((id, name), pane)| {
            let attached = self.clients.iter().filter(|(_, shown)| shown == id).count();
            format!(
                "{n}<812{n}{start}{n}${id}{n}{created}{n}{attached}{n}@{pane}{n}%{pane}{n}0{n}/dev/pts/{pane}{n}bash{n}{n}{n}{n}{n}{destroy}{n}{name}{n}>\n"
            )
        });
        let panes: String = panes.collect();
        let clients = self.clients.iter().map(|(pid, id)| {
            let pane = id * 100;
            format!("{n}[812{n}{start}{n}{pid}{n}${id}{n}@{pane}{n}%{pane}{n}]\n")
        });
        let clients: String = clients.collect();
        let exit = self.exit_unattached;
        let (status, error) = match self.sessions.is_empty() {
            true => (1, "no server running on /tmp/tmux-1000/default\n"),
            false => (0, ""),
        };
        let stdout = format!(
            "{n}BEGIN\n{n}Vtmux 3.4\n{panes}{n}P{status}\n{clients}{n}C{status}\n{n}X{exit}\n{n}T1798300200\n{n}END\n"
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
pub fn billing(port: u16) -> SavedSession {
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
    pub fn open_session(&self, server: NodeId, session: SavedSession, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| {
            main.open_session(server, session, window, cx);
        });
        self.frame(cx);
    }

    /// The connection of the tab goes, and this one takes its place.
    pub fn wire(&self, index: usize, cx: &mut TestAppContext) -> Wire {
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
    // The tree wants to know the sessions too.
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    (fixture, id, server, wire)
}

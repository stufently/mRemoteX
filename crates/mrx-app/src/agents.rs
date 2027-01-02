//! What the agents on the servers are doing, for the tree, the tabs and everybody who counts those
//! that wait. The rules are in `mrx-agent`. This knows which panes and tabs there are, which one is
//! on the screen, and what time it is.

mod drawn;
pub mod ended;
mod entry;
pub mod icon;
mod known;
mod mark;
pub mod question;
mod refresh;
mod screen;
mod seen;
pub mod waiting;

use std::collections::{BTreeMap, HashSet};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::{Context, Entity, Subscription, Task};
use mrx_agent::{PaneId, Raw, Seen, Status};
use mrx_core::{Agent, NodeId};
use mrx_tmux::SessionKey;
use mrx_tmux::poll::Found;

use crate::tmux::Sessions;
use crate::workspace::Workspace;
use drawn::Drawn;
pub use drawn::InPane;
use entry::Entry;
pub use mark::Mark;
use question::{Before, Heard};
use waiting::Visit;

/// A tab with a connection that works.
pub struct TabNow {
    pub id: u64,
    /// Of the tree. None: a quick connection or a local shell, or the server has another login now.
    pub server: Option<NodeId>,
    /// The process of its client of tmux.
    pub client: Option<u32>,
    pub has_agent: bool,
}

/// What the window shows.
#[derive(Default)]
pub struct Open {
    pub tabs: Vec<TabNow>,
    /// The tab that a person looks at.
    pub on_screen: Option<u64>,
}

/// A client of tmux by the last answer.
struct Client {
    pid: u32,
    /// What is on its screen.
    pane: PaneId,
    /// A tab here had it then.
    is_ours: bool,
}

pub struct Agents {
    sessions: Entity<Sessions>,
    workspace: Entity<Workspace>,
    panes: BTreeMap<PaneId, Entry>,
    clients: BTreeMap<NodeId, Vec<Client>>,
    heard: BTreeMap<NodeId, Heard>,
    /// By tab: what this program has brought to the front since that answer.
    brought: BTreeMap<u64, PaneId>,
    /// Of the tabs without tmux.
    tabs: BTreeMap<u64, Entry>,
    open: Open,
    /// Those that wait and were gone to in this round.
    visited: Vec<Visit>,
    seen: Seen,
    drawn: Drawn,
    /// For the next change without a report.
    timer: Option<(Instant, Task<()>)>,
    _sessions: Subscription,
}

fn pane_id(server: NodeId, session: &SessionKey, pane: u32) -> PaneId {
    PaneId {
        server,
        server_pid: session.server_pid,
        server_start: session.server_start,
        pane,
    }
}

impl Agents {
    pub fn new(
        sessions: Entity<Sessions>,
        workspace: Entity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Self {
        let seen = seen::read(&workspace.read(cx).document.session.seen);
        Self {
            _sessions: cx.observe(&sessions, |this, _, cx| this.refresh(cx)),
            sessions,
            workspace,
            panes: BTreeMap::new(),
            clients: BTreeMap::new(),
            heard: BTreeMap::new(),
            brought: BTreeMap::new(),
            tabs: BTreeMap::new(),
            open: Open::default(),
            visited: Vec::new(),
            seen,
            drawn: Drawn::default(),
            timer: None,
        }
    }

    /// The server has answered. Call `sync` before, so that our own clients are known.
    pub fn updated(&mut self, server: NodeId, found: &Found, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let before = self.heard_from(server);
        let mut there = HashSet::new();
        for session in &found.sessions {
            for pane in &session.panes {
                let id = pane_id(server, &session.key, pane.pane);
                // The sessions of one group have the same panes.
                let Some(agent) = pane.agent.filter(|_| there.insert(id)) else {
                    continue;
                };
                let entry = Entry::of(self.panes.entry(id), agent, now);
                entry.update(pane.raw.clone(), found.server_now, before, now);
                if entry.end().is_some_and(|end| self.seen.has(&id, end)) {
                    entry.look();
                }
            }
        }
        self.panes
            .retain(|id, _| id.server != server || there.contains(id));
        self.follow_clients(server, found);
        self.look(cx);
        self.refresh(cx);
    }

    /// The agent of a tab without tmux has said something. None: it is gone.
    pub fn tab(&mut self, tab: u64, report: Option<(Agent, Raw)>, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        match report {
            Some((agent, raw)) => {
                let entry = Entry::of(self.tabs.entry(tab), agent, now);
                // Nobody sends the time of the server here.
                let today = SystemTime::now().duration_since(UNIX_EPOCH);
                let today = today.unwrap_or_default().as_secs();
                entry.update(Some(raw), today, Before::Answer, now);
            }
            None => {
                self.tabs.remove(&tab);
            }
        }
        self.look(cx);
        self.refresh(cx);
    }

    /// Call it after each change of the tabs and of what is on the screen.
    pub fn sync(&mut self, open: Open, cx: &mut Context<Self>) {
        self.tabs.retain(|id, _| {
            let mut tabs = open.tabs.iter();
            tabs.any(|tab| tab.id == *id && tab.has_agent)
        });
        self.brought.retain(|id, _| {
            let mut tabs = open.tabs.iter();
            tabs.any(|tab| tab.id == *id)
        });
        self.open = open;
        self.look(cx);
        self.refresh(cx);
    }

    /// The most important status on a server, also of the tabs without tmux, and whether it is a
    /// guess. None: no agent, or nobody knows what it does now.
    pub fn of_server(&self, server: NodeId) -> Option<(Status, bool)> {
        self.drawn.servers.get(&server)?.all
    }

    /// Only of the agents that have no row under their server.
    pub fn without_row(&self, server: NodeId) -> Option<(Status, bool)> {
        self.drawn.servers.get(&server)?.without_row
    }

    /// The agents in the panes of a session.
    pub fn of_session(&self, server: NodeId, session: &SessionKey) -> &[InPane] {
        let server = self.drawn.servers.get(&server);
        let panes = server.and_then(|server| server.sessions.get(session));
        panes.map_or(&[], Vec::as_slice)
    }

    /// `session`: what the tab shows of tmux.
    pub fn of_tab(&self, tab: u64, session: Option<(NodeId, SessionKey)>) -> Option<Mark> {
        match session {
            Some((server, session)) => Mark::of_session(self.of_session(server, &session)),
            None => self.drawn.tabs.get(&tab).map(Mark::of),
        }
    }
}

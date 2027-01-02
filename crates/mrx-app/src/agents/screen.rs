//! What the tabs have on their screens, and what a person types there.

use gpui_kit::{App, Context};
use mrx_agent::PaneId;
use mrx_core::NodeId;
use mrx_tmux::SessionKey;
use mrx_tmux::pane::PaneTarget;
use mrx_tmux::poll::Found;

use super::drawn::live;
use super::waiting::Place;
use super::{Agents, Client, Sessions, TabNow, pane_id};

impl Agents {
    /// The pane that the client of tmux in this tab shows. None: not known now.
    pub(super) fn pane_in(&self, tab: &TabNow, sessions: &Sessions) -> Option<PaneId> {
        // An old answer does not tell what is on the screen now.
        let server = tab.server?;
        live(sessions, server)?;
        let brought = self.brought.get(&tab.id).copied();
        brought.filter(|pane| pane.server == server).or_else(|| {
            let mut clients = self.clients.get(&server)?.iter();
            let client = clients.find(|client| Some(client.pid) == tab.client)?;
            Some(client.pane)
        })
    }

    /// Whether an agent is in front in this tab, as far as somebody knows.
    pub fn is_in_front(&self, tab: u64, cx: &App) -> bool {
        let open = self.open.tabs.iter().find(|open| open.id == tab);
        let pane = open.and_then(|open| self.pane_in(open, self.sessions.read(cx)));
        match pane {
            Some(pane) => self.panes.contains_key(&pane),
            None => self.tabs.contains_key(&tab),
        }
    }

    /// This program has brought the pane to the front in the tab. The next answer with the client
    /// of the tab says what is there then.
    pub fn brought(
        &mut self,
        tab: u64,
        server: NodeId,
        session: &SessionKey,
        pane: PaneTarget,
        cx: &mut Context<Self>,
    ) {
        let pane = pane_id(server, session, pane.pane);
        self.brought.insert(tab, pane);
        self.look(cx);
        self.refresh(cx);
    }

    /// A person has typed something into this tab.
    pub fn typed(&mut self, tab: u64, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let mut tabs = self.open.tabs.iter();
        let pane = tabs.find(|open| open.id == tab);
        let pane = pane.and_then(|tab| self.pane_in(tab, self.sessions.read(cx)));
        let entry = match pane {
            Some(pane) => self.panes.get_mut(&pane),
            None => self.tabs.get_mut(&tab),
        };
        if let Some(entry) = entry {
            entry.typed(now);
            self.refresh(cx);
        }
    }

    /// A person has answered the agent there from a notification.
    pub fn answered(&mut self, place: Place, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let entry = match place {
            Place::Pane(pane) => self.panes.get_mut(&pane),
            Place::Tab(tab) => self.tabs.get_mut(&tab),
        };
        if let Some(entry) = entry {
            entry.typed(now);
            self.refresh(cx);
        }
    }

    pub(super) fn follow_clients(&mut self, server: NodeId, found: &Found) {
        let tmux = found.sessions.first().map(|session| session.key);
        let clients = tmux.into_iter().flat_map(|tmux| {
            let clients = found.clients.iter().flatten();
            clients.map(move |client| (client.pid, pane_id(server, &tmux, client.pane)))
        });
        let clients = clients.map(|(pid, pane)| Client {
            pid,
            pane,
            is_ours: self.is_open(pid, server),
        });
        let clients: Vec<_> = clients.collect();
        let has_list = found.clients.is_some();
        self.brought.retain(|id, pane| {
            let mut tabs = self.open.tabs.iter();
            let client = tabs.find(|tab| tab.id == *id).and_then(|tab| tab.client);
            let mut clients = clients.iter();
            pane.server != server || has_list && !clients.any(|found| Some(found.pid) == client)
        });
        self.clients.insert(server, clients);
    }

    pub(super) fn is_open(&self, client: u32, server: NodeId) -> bool {
        let mut tabs = self.open.tabs.iter();
        tabs.any(|tab| tab.client == Some(client) && tab.server == Some(server))
    }
}

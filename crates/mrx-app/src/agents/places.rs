//! Where the agents are: in words, by server, and for the tree those in tabs without tmux.

use gpui_kit::{App, Context, SharedString};
use mrx_core::NodeId;

use super::entry::Sign;
use super::waiting::{Place, Waiting};
use super::{Agents, Open};
use crate::strings;
use crate::visible::short_text;

/// An agent in a tab without tmux.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InTab {
    pub id: u64,
    /// Safe to show.
    pub title: SharedString,
    pub sign: Sign,
}

impl Agents {
    /// In the order of the tabs. One that is also in a pane is not here.
    pub fn in_tabs(&self, server: NodeId) -> impl Iterator<Item = InTab> {
        let tabs = self.open.tabs.iter();
        let tabs = tabs
            .filter(move |tab| tab.server == Some(server) && self.drawn.counted.contains(&tab.id));
        tabs.filter_map(|tab| {
            Some(InTab {
                id: tab.id,
                title: short_text(&tab.title).into(),
                sign: self.drawn.tabs.get(&tab.id)?.clone(),
            })
        })
    }

    /// Those that wait on this server, or on all servers in this folder. None: everywhere.
    pub fn waiting_below(&self, node: Option<NodeId>, cx: &App) -> Vec<Waiting> {
        let mut all = self.waiting();
        if let Some(node) = node {
            let tree = &self.workspace.read(cx).document.tree;
            all.retain(|agent| {
                let server = self.server_of(agent.place);
                let mut above = std::iter::successors(server, |id| tree.get(*id)?.parent);
                above.any(|id| id == node)
            });
        }
        all
    }

    /// None: a quick connection, or the server has another login now.
    fn server_of(&self, place: Place) -> Option<NodeId> {
        match place {
            Place::Pane(pane) => Some(pane.server),
            Place::Tab(id) => self.open.tabs.iter().find(|tab| tab.id == id)?.server,
        }
    }

    /// Each agent and its place, safe to show.
    pub fn places(&self, waiting: &[Waiting], cx: &App) -> Vec<String> {
        let places = waiting.iter();
        places.map(|agent| self.place_of(agent, cx)).collect()
    }

    fn place_of(&self, waiting: &Waiting, cx: &App) -> String {
        let agent = waiting.agent;
        match waiting.place {
            Place::Tab(id) => {
                let tab = self.open.tabs.iter().find(|tab| tab.id == id);
                let title = tab.map(|tab| tab.title.as_ref());
                strings::agent_in_tab(agent, title.unwrap_or_default())
            }
            Place::Pane(pane) => {
                let tree = &self.workspace.read(cx).document.tree;
                let server = tree.get(pane.server).map(|node| node.name.as_str());
                let session = self.session_of(pane).and_then(|(key, _)| {
                    let sessions = self.sessions.read(cx);
                    sessions.saved(pane.server, &key)
                });
                let session = session.map(|session| session.name);
                let (session, server) = (session.unwrap_or_default(), server.unwrap_or_default());
                strings::agent_in_session(agent, &session, server)
            }
        }
    }

    /// The titles of the tabs now. Programs on the servers change them all the time.
    pub fn name_tabs<'a>(
        &mut self,
        titles: impl Iterator<Item = (u64, &'a SharedString)>,
        cx: &mut Context<Self>,
    ) {
        let mut has_changed = false;
        for (id, title) in titles {
            let mut tabs = self.open.tabs.iter_mut();
            if let Some(tab) = tabs.find(|tab| tab.id == id && tab.title != *title) {
                tab.title = title.clone();
                // Nobody shows the others.
                has_changed |= self.tabs.contains_key(&id);
            }
        }
        if has_changed {
            cx.notify();
        }
    }

    pub(super) fn take_open(&mut self, open: Open, cx: &mut Context<Self>) {
        self.name_tabs(open.tabs.iter().map(|tab| (tab.id, &tab.title)), cx);
        // The hints name these.
        let shown = |open: &Open| -> Vec<_> { open.tabs.iter().map(|tab| tab.session).collect() };
        if shown(&self.open) != shown(&open) {
            cx.notify();
        }
        self.open = open;
    }
}

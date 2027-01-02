//! The tree of folders and servers. It exists only while the data is open.

mod actions;
mod agent_row;
mod bell;
mod branches;
mod clipboard_menu;
mod count;
mod delete;
mod drag;
mod look;
mod main_menu;
mod menu;
mod new_server;
mod parts;
mod rename;
mod request;
mod row;
mod rows;
mod selection;
mod session_row;
mod tab_row;
mod view;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::tree::{TreeEvent, TreeState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, Focusable as _, KeyBinding, SharedString, Subscription,
    Window, actions,
};
use mrx_agent::Status;
use mrx_core::{NodeId, Tree};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::agents::Agents;
use crate::strings;
use crate::tmux::Sessions;
use crate::workspace::Workspace;
use branches::Branch;
pub use branches::RowId;
use drag::Drop;
pub use menu::ask_to_copy;
use rename::Renaming;
pub use request::{Selected, TreeRequest};
use rows::{Below, Found, Rows, folders_of};

const KEY_CONTEXT: &str = "Servers";

actions!(servers, [OpenNode, RenameNode, DeleteNode, FindNode]);

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // Only where the tree has the keyboard: Delete in the terminal stays with the terminal.
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("enter", OpenNode, context),
        KeyBinding::new("f2", RenameNode, context),
        KeyBinding::new("delete", DeleteNode, context),
        KeyBinding::new("ctrl-f", FindNode, context),
    ]);
}

pub struct TreeView {
    workspace: Entity<Workspace>,
    list: Entity<TreeState>,
    sessions: Entity<Sessions>,
    agents: Entity<Agents>,
    nodes: HashMap<SharedString, RowId>,
    /// The agents that have no row of their own now.
    marks: HashMap<NodeId, (Status, bool)>,
    /// What the rows were made from.
    shown: (Tree, Vec<NodeId>),
    branches: BTreeMap<NodeId, Branch>,
    /// Servers whose sessions are hidden, until the program ends.
    folded: BTreeSet<NodeId>,
    search: Entity<InputState>,
    found: Option<Found>,
    selected: Option<RowId>,
    /// What is on the screen.
    current: Option<RowId>,
    /// The row with it, or the closed one that hides it.
    here: Option<RowId>,
    renaming: Option<Renaming>,
    /// Where the dragged row would go.
    drop: Option<Drop>,
    _events: [Subscription; 6],
}

impl EventEmitter<TreeRequest> for TreeView {}
impl EventEmitter<Selected> for TreeView {}

impl TreeView {
    pub fn new(
        workspace: Entity<Workspace>,
        sessions: Entity<Sessions>,
        agents: Entity<Agents>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = cx.new(|cx| TreeState::new(cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(strings::SEARCH));
        let events = [
            cx.observe(&workspace, |this, _, cx| this.follow(cx)),
            cx.observe(&sessions, |this, _, cx| this.follow_sessions(cx)),
            cx.observe(&agents, |this, _, cx| {
                this.follow_sessions(cx);
                // The rows ask them who waits and where, also if the rows are the same.
                cx.notify();
            }),
            cx.observe(&list, |this, _, cx| this.take_selection(cx)),
            cx.subscribe(&list, |this, _, event, cx| match event {
                TreeEvent::Expanded(key) => this.set_open(key, true, cx),
                TreeEvent::Collapsed(key) => this.set_open(key, false, cx),
            }),
            cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
                InputEvent::Change => this.search(cx),
                InputEvent::PressEnter { .. } => this.go_to_first_match(window, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            }),
        ];
        let mut this = Self {
            workspace,
            list,
            sessions,
            agents,
            nodes: HashMap::new(),
            marks: HashMap::new(),
            shown: Default::default(),
            branches: BTreeMap::new(),
            folded: BTreeSet::new(),
            search,
            found: None,
            selected: None,
            current: None,
            here: None,
            renaming: None,
            drop: None,
            _events: events,
        };
        this.rebuild(cx);
        this
    }

    /// The document has changed, or only a save has ended.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let document = &self.workspace.read(cx).document;
        let is_other_tree = self.shown.0 != document.tree;
        if is_other_tree && let Some(found) = &mut self.found {
            let query = self.search.read(cx).text().to_string();
            *found = found.again(&document.tree, &query);
        }
        if is_other_tree || self.shown.1 != document.session.expanded {
            self.rebuild(cx);
        }
        self.follow_sessions(cx);
    }

    /// Another tab is on the screen. This moves neither the selection nor the rows.
    pub fn show_current(&mut self, current: Option<RowId>, cx: &mut Context<Self>) {
        if self.current != current {
            self.current = current;
            self.rebuild(cx);
        }
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let document = &self.workspace.read(cx).document;
        let (tree, expanded) = (&document.tree, &document.session.expanded);
        let below = Below {
            branches: &self.branches,
            folded: &self.folded,
            current: self.current,
        };
        let rows = Rows::new(tree, expanded, self.found.as_ref(), below);
        // What is selected can be in a folder that has just been closed, or a session that has
        // ended.
        let around = self.selected.into_iter().flat_map(|row| {
            let nodes = std::iter::once(row.node()).chain(folders_of(tree, row.node()));
            let sessions = std::iter::once(row).chain(row.session());
            sessions.chain(nodes.map(RowId::Node))
        });
        let around: Vec<_> = around.map(RowId::key).collect();
        self.shown = (tree.clone(), expanded.clone());
        (self.nodes, self.marks, self.here) = (rows.nodes, rows.marks, rows.here);
        self.list.update(cx, |list, cx| {
            list.set_items(rows.items, cx);
            let index = around.iter().find_map(|key| list.index_of(key));
            list.set_selected_index(index, cx);
        });
        cx.notify();
    }

    /// The row that is marked as the place for the dragged one.
    #[cfg(test)]
    pub fn marked_row(&self) -> Option<NodeId> {
        self.drop.map(Drop::row)
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.list.focus_handle(cx).focus(window, cx);
    }
}

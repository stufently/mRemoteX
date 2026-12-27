//! The tree of folders and servers. It exists only while the data is open.

mod actions;
mod delete;
mod drag;
mod look;
mod menu;
mod new_server;
mod rename;
mod row;
mod rows;
mod selection;
mod view;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::tree::{TreeEvent, TreeState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, Focusable as _, KeyBinding, SharedString, Subscription,
    Window, actions,
};
use mrx_core::{NodeId, Tree};
use std::collections::HashMap;

use crate::strings;
use crate::workspace::Workspace;
use drag::Drop;
pub use menu::ask_to_copy;
use rename::Renaming;
use rows::{Found, Rows, folders_of};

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

/// What the window has to do for a server.
pub enum TreeRequest {
    Open(NodeId),
    ReplaceKey(NodeId),
}

/// Another node is selected, or none.
pub struct Selected(pub Option<NodeId>);

pub struct TreeView {
    workspace: Entity<Workspace>,
    list: Entity<TreeState>,
    nodes: HashMap<SharedString, NodeId>,
    /// What the rows were made from.
    shown: (Tree, Vec<NodeId>),
    search: Entity<InputState>,
    found: Option<Found>,
    selected: Option<NodeId>,
    renaming: Option<Renaming>,
    /// Where the dragged row would go.
    drop: Option<Drop>,
    _events: [Subscription; 4],
}

impl EventEmitter<TreeRequest> for TreeView {}
impl EventEmitter<Selected> for TreeView {}

impl TreeView {
    pub fn new(workspace: Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| TreeState::new(cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(strings::SEARCH));
        let events = [
            cx.observe(&workspace, |this, _, cx| this.follow(cx)),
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
            nodes: HashMap::new(),
            shown: Default::default(),
            search,
            found: None,
            selected: None,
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
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let document = &self.workspace.read(cx).document;
        let (tree, expanded) = (&document.tree, &document.session.expanded);
        let rows = Rows::new(tree, expanded, self.found.as_ref());
        // What is selected can be in a folder that has just been closed.
        let around = self.selected.into_iter().flat_map(|id| {
            let folders = folders_of(tree, id);
            std::iter::once(id).chain(folders)
        });
        let around: Vec<_> = around
            .map(|id| SharedString::from(id.to_string()))
            .collect();
        self.shown = (tree.clone(), expanded.clone());
        self.nodes = rows.nodes;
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

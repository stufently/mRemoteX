//! What the keys, the menus and the mouse do in the tree.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Focusable as _, Window};
use mrx_core::{Command, NodeId, NodeKind};
use mrx_tmux::pane::PaneTarget;

use super::branches::RowId;
use super::drag::{self, Drop};
use super::{DeleteNode, FindNode, OpenNode, RenameNode, TreeRequest, TreeView};
use crate::changes::{self, Outcome};
use crate::strings;

impl TreeView {
    /// The row that a key means. None while a question is open or a name is being typed.
    fn row_for_key(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<RowId> {
        let has_keyboard = self.list.focus_handle(cx).is_focused(window);
        let is_free = has_keyboard && self.renaming.is_none() && !window.has_active_dialog(cx);
        self.selected.filter(|_| is_free)
    }

    pub(super) fn on_open(&mut self, _: &OpenNode, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.row_for_key(window, cx) {
            self.open(row, cx);
        }
    }

    pub(super) fn on_rename(
        &mut self,
        _: &RenameNode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = self.row_for_key(window, cx);
        if let Some(id) = row.and_then(RowId::only_node) {
            self.rename(id, window, cx);
        }
    }

    pub(super) fn on_delete(
        &mut self,
        _: &DeleteNode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = self.row_for_key(window, cx);
        if let Some(id) = row.and_then(RowId::only_node) {
            self.ask_to_delete(id, window, cx);
        }
    }

    pub(super) fn on_find(&mut self, _: &FindNode, window: &mut Window, cx: &mut Context<Self>) {
        self.find(window, cx);
    }

    /// Also while the tree is hidden.
    pub fn find(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(TreeRequest::ShowSide);
        self.search.update(cx, |search, cx| {
            search.focus(window, cx);
            search.select_all(window, cx);
        });
    }

    fn is_folder(&self, id: NodeId, cx: &Context<Self>) -> Option<bool> {
        let node = self.workspace.read(cx).document.tree.get(id)?;
        Some(node.kind == NodeKind::Folder)
    }

    /// Enter or a double click. Nothing here opens a connection of another program.
    pub(super) fn open(&mut self, row: RowId, cx: &mut Context<Self>) {
        let id = match row {
            RowId::Node(id) => id,
            RowId::Session(server, key) => {
                return cx.emit(TreeRequest::OpenSession(server, key));
            }
            RowId::Tab(_, tab) => return cx.emit(TreeRequest::OpenTab(tab)),
            RowId::Agent(server, key, pane) => {
                let mut agents = self.agents.read(cx).of_session(server, &key).iter();
                if let Some(agent) = agents.find(|agent| agent.pane == pane) {
                    let window = agent.window;
                    let target = PaneTarget { window, pane };
                    cx.emit(TreeRequest::OpenAgent(server, key, target));
                }
                return;
            }
        };
        let node = self.workspace.read(cx).document.tree.get(id);
        match node.map(|node| &node.kind) {
            Some(NodeKind::Folder) => self.toggle(id, cx),
            Some(NodeKind::Server { .. }) => cx.emit(TreeRequest::Open(id)),
            Some(NodeKind::Foreign { .. }) | None => {}
        }
    }

    /// The selected folder, or the one around the selected server or its session.
    pub(super) fn folder_for_new(&self, cx: &Context<Self>) -> Option<NodeId> {
        let selected = self.selected?.node();
        match self.is_folder(selected, cx)? {
            true => Some(selected),
            false => self.workspace.read(cx).document.tree.get(selected)?.parent,
        }
    }

    pub(super) fn add_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parent = self.folder_for_new(cx);
        let make = Rc::new(move |_: &_| {
            let name = strings::NEW_FOLDER.to_owned();
            Some(Command::AddFolder { parent, name })
        });
        let this = cx.entity();
        changes::run(
            &self.workspace,
            make,
            window,
            cx,
            move |outcome, window, cx| {
                if let Outcome::Done(Some(id)) = outcome {
                    this.update(cx, |this, cx| {
                        this.reveal(id, window, cx);
                        this.rename(id, window, cx);
                    });
                } else {
                    changes::tell_failure(outcome, window, cx);
                }
            },
        );
    }

    pub(super) fn duplicate(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let make = Rc::new(move |_: &_| Some(Command::Duplicate { id }));
        let this = cx.entity();
        changes::run(
            &self.workspace,
            make,
            window,
            cx,
            move |outcome, window, cx| {
                if let Outcome::Done(Some(id)) = outcome {
                    this.update(cx, |this, cx| {
                        this.reveal(id, window, cx);
                        // The copy of a server needs another host.
                        if this.is_folder(id, cx) == Some(false) {
                            cx.emit(TreeRequest::ShowProperties);
                        }
                    });
                } else {
                    changes::tell_failure(outcome, window, cx);
                }
            },
        );
    }

    /// No target: under all rows.
    pub(super) fn drop_on(
        &mut self,
        moved: NodeId,
        to: Option<Drop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop = None;
        cx.notify();
        let tree = &self.workspace.read(cx).document.tree;
        if drag::place(tree, moved, to).is_none() {
            return;
        }
        // The place can be another one after a question.
        let make = Rc::new(move |document: &mrx_core::Document| {
            let (parent, index) = drag::place(&document.tree, moved, to)?;
            Some(Command::Move {
                id: moved,
                parent,
                index,
            })
        });
        changes::run(&self.workspace, make, window, cx, changes::tell_failure);
    }
}

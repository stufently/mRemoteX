//! What the keys, the menus and the mouse do in the tree.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Focusable as _, Window};
use mrx_core::{Command, NodeId, NodeKind};

use super::drag::{self, Drop};
use super::rows::{below, count_below};
use super::{DeleteNode, FindNode, OpenNode, RenameNode, TreeRequest, TreeView};
use crate::changes::{self, Outcome};
use crate::question::Question;
use crate::strings;
use crate::visible::visible_text;

impl TreeView {
    /// The node that a key means. None while a question is open or a name is being typed.
    fn node_for_key(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<NodeId> {
        let has_keyboard = self.list.focus_handle(cx).is_focused(window);
        let is_free = has_keyboard && self.renaming.is_none() && !window.has_active_dialog(cx);
        self.selected.filter(|_| is_free)
    }

    pub(super) fn on_open(&mut self, _: &OpenNode, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.node_for_key(window, cx) {
            self.open(id, cx);
        }
    }

    pub(super) fn on_rename(
        &mut self,
        _: &RenameNode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.node_for_key(window, cx) {
            self.rename(id, window, cx);
        }
    }

    pub(super) fn on_delete(
        &mut self,
        _: &DeleteNode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.node_for_key(window, cx) {
            self.ask_to_delete(id, window, cx);
        }
    }

    pub(super) fn on_find(&mut self, _: &FindNode, window: &mut Window, cx: &mut Context<Self>) {
        self.find(window, cx);
    }

    pub(super) fn find(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| {
            search.focus(window, cx);
            search.select_all(window, cx);
        });
    }

    fn is_folder(&self, id: NodeId, cx: &Context<Self>) -> Option<bool> {
        let node = self.workspace.read(cx).document.tree.get(id)?;
        Some(node.kind == NodeKind::Folder)
    }

    /// Enter or a double click.
    pub(super) fn open(&mut self, id: NodeId, cx: &mut Context<Self>) {
        match self.is_folder(id, cx) {
            Some(true) => self.toggle(id, cx),
            Some(false) => cx.emit(TreeRequest::Open(id)),
            None => {}
        }
    }

    /// The selected folder, or the one around the selected server.
    pub(super) fn folder_for_new(&self, cx: &Context<Self>) -> Option<NodeId> {
        let selected = self.selected?;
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
                    this.update(cx, |this, cx| this.reveal(id, window, cx));
                } else {
                    changes::tell_failure(outcome, window, cx);
                }
            },
        );
    }

    pub(super) fn ask_to_delete(
        &mut self,
        id: NodeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree = &self.workspace.read(cx).document.tree;
        let Some(node) = tree.get(id) else {
            return;
        };
        let (folders, servers) = count_below(tree, id);
        let is_folder = node.kind == NodeKind::Folder;
        let question = Question {
            title: strings::delete_question(&visible_text(&node.name)).into(),
            text: vec![strings::delete_text(is_folder, folders, servers).into()],
            names: Vec::new(),
            agree: ("delete-agree", strings::DELETE),
        };
        let asked = below(tree, id);
        let this = cx.weak_entity();
        let answer = move |yes, window: &mut Window, cx: &mut App| {
            if yes {
                let _ = this.update(cx, |this, cx| this.delete(id, &asked, window, cx));
            }
        };
        changes::ask(&self.workspace, question, window, cx, answer);
    }

    /// `asked`: what was in the folder when the user saw the question.
    fn delete(
        &mut self,
        id: NodeId,
        asked: &[NodeId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if below(&self.workspace.read(cx).document.tree, id) != asked {
            return self.ask_to_delete(id, window, cx);
        }
        let make = Rc::new(move |_: &_| Some(Command::Remove { id }));
        changes::run(&self.workspace, make, window, cx, changes::tell_failure);
        self.focus(window, cx);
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

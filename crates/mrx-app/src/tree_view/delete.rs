//! Deleting a row, after a question that says what goes with it.

use std::rc::Rc;

use gpui_kit::{App, Context, Window};
use mrx_core::{Command, NodeId, NodeKind};

use super::TreeView;
use super::count::{below, count_below};
use crate::changes;
use crate::question::Question;
use crate::strings;
use crate::visible::visible_text;

impl TreeView {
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
        let is_folder = node.kind == NodeKind::Folder;
        let question = Question {
            title: strings::delete_question(&visible_text(&node.name)).into(),
            text: vec![strings::delete_text(is_folder, count_below(tree, id)).into()],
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
}

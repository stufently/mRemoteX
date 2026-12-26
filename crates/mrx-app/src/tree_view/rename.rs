//! Another name for a node, in its row.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use mrx_core::{Command, NodeId};
use std::rc::Rc;

use super::TreeView;
use crate::changes;
use crate::visible::visible_text;

pub struct Renaming {
    pub id: NodeId,
    pub name: Entity<InputState>,
    /// The name as it was shown.
    old: String,
    _events: Subscription,
}

impl TreeView {
    pub(super) fn rename(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(node) = self.workspace.read(cx).document.tree.get(id) else {
            return;
        };
        let old = visible_text(&node.name);
        let name = cx.new(|cx| InputState::new(window, cx).default_value(old.clone()));
        let events = cx.subscribe_in(&name, window, |this, name, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.end_rename(true, window, cx),
            // The field keeps the focus when the user goes to another program.
            InputEvent::Blur if !name.focus_handle(cx).is_focused(window) => {
                this.keep_name(window, cx);
            }
            _ => {}
        });
        name.update(cx, |name, cx| {
            name.focus(window, cx);
            name.select_all(window, cx);
        });
        self.renaming = Some(Renaming {
            id,
            name,
            old,
            _events: events,
        });
        cx.notify();
    }

    /// Enter or Escape: the tree has the keyboard again.
    pub(super) fn end_rename(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        if keep {
            self.keep_name(window, cx);
        }
        self.renaming = None;
        self.focus(window, cx);
        cx.notify();
    }

    fn keep_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Renaming { id, name, old, .. }) = self.renaming.take() else {
            return;
        };
        cx.notify();
        let name = name.read(cx).text().to_string().trim().to_owned();
        // An empty one means that the user does not want another name.
        if name.is_empty() || name == old {
            return;
        }
        let make = Rc::new(move |_: &_| {
            let name = name.clone();
            Some(Command::Rename { id, name })
        });
        changes::run(&self.workspace, make, window, cx, changes::tell_failure);
    }
}

//! "+ Server": the address and the name.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Subscription, WeakEntity, Window, px};
use mrx_core::{Command, NodeId};

use super::{TreeRequest, TreeView};
use crate::changes::{self, Outcome};
use crate::strings;

struct NewServer {
    tree: WeakEntity<TreeView>,
    parent: Option<NodeId>,
    host: Entity<InputState>,
    name: Entity<InputState>,
    problem: Option<SharedString>,
    /// An answer is on its way.
    busy: bool,
    dialog: Rc<Cell<Option<DialogId>>>,
    _enter: [Subscription; 2],
}

impl TreeView {
    /// The new server goes into this folder.
    pub(super) fn ask_for_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parent = self.folder_for_new(cx);
        let tree = cx.weak_entity();
        let dialog: Rc<Cell<Option<DialogId>>> = Rc::default();
        let form = cx.new(|cx| NewServer::new(tree, parent, dialog.clone(), window, cx));
        let host = form.read(cx).host.clone();
        let id = window.open_dialog(cx, move |this, _, _| {
            this.width(px(420.))
                .title(strings::NEW_SERVER)
                // A click next to the window must not lose what was typed.
                .overlay_closable(false)
                // Enter in a field also asks the dialog to close.
                .on_ok(|_, _, _| false)
                .child(form.clone())
        });
        dialog.set(Some(id));
        host.update(cx, |host, cx| host.focus(window, cx));
    }
}

impl NewServer {
    fn new(
        tree: WeakEntity<TreeView>,
        parent: Option<NodeId>,
        dialog: Rc<Cell<Option<DialogId>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let host = cx.new(|cx| InputState::new(window, cx).placeholder(strings::HOST_EXAMPLE));
        let name = cx.new(|cx| InputState::new(window, cx));
        let enter = [&host, &name].map(|field| {
            cx.subscribe_in(field, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.add(window, cx);
                }
            })
        });
        Self {
            tree,
            parent,
            host,
            name,
            problem: None,
            busy: false,
            dialog,
            _enter: enter,
        }
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.upgrade() else {
            return;
        };
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let text = |field: &Entity<InputState>| field.read(cx).text().to_string().trim().to_owned();
        let (parent, host, name) = (self.parent, text(&self.host), text(&self.name));
        let make = Rc::new(move |_: &_| {
            let name = if name.is_empty() { &host } else { &name };
            Some(Command::AddServer {
                parent,
                name: name.clone(),
                host: host.clone(),
            })
        });
        let workspace = tree.read(cx).workspace.clone();
        let this = cx.entity();
        changes::run(&workspace, make, window, cx, move |outcome, window, cx| {
            this.update(cx, |this, cx| {
                this.busy = false;
                match outcome {
                    Outcome::Done(created) => {
                        this.close(window, cx);
                        tree.update(cx, |tree, cx| {
                            if let Some(id) = created {
                                tree.reveal(id, window, cx);
                                // Its user and its password are still missing.
                                cx.emit(TreeRequest::ShowProperties);
                            }
                            tree.focus(window, cx);
                        });
                    }
                    Outcome::Failed(error) => {
                        this.problem = Some(strings::command_failed(&error).into());
                    }
                    Outcome::Refused => {}
                }
                cx.notify();
            });
        });
    }
}

impl Render for NewServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let field = |id: &'static str, label: &'static str, state| {
            v_flex()
                .gap_1()
                .child(Label::new(label).id(label).text_xs().text_color(muted))
                .child(Input::new(state).id(id).aria_label(label))
        };
        v_flex()
            .gap_3()
            .child(field("new-host", strings::PROPERTY_HOST, &self.host))
            .child(field("new-name", strings::NEW_SERVER_NAME, &self.name))
            .children(self.problem.clone().map(|problem| {
                Label::new(problem)
                    .id("new-server-problem")
                    .text_sm()
                    .text_color(danger)
            }))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("new-server-cancel")
                            .label(strings::CANCEL)
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    )
                    .child(
                        Button::new("new-server-add")
                            .primary()
                            .label(strings::ADD)
                            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
                    ),
            )
    }
}

//! The properties of the selected node, under the tree. A saved password never comes here.

mod closing;
mod edit;
mod fields;
mod foreign_view;
mod key;
mod login_view;
mod secrets;
mod view;

use std::rc::Weak;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, Focusable as _, SharedString, Subscription, Window, point,
    px,
};
use mrx_core::{NodeId, SecretKind};

use crate::strings;
use crate::workspace::Workspace;
use fields::Field;
pub use fields::other_keys;
pub use key::use_key;

/// Called after a change that was made.
type Then = Box<dyn FnOnce(&mut Window, &mut App)>;

/// They are in the order of `Field::ALL`.
struct TextField {
    input: Entity<InputState>,
    /// What the program has put there. Another text was typed.
    filled: String,
    /// The user has chosen "Own", and the node has no value of its own yet.
    opened: bool,
    /// Why the text was refused. It stays until this field is right or put back.
    problem: Option<SharedString>,
}

pub struct Properties {
    workspace: Entity<Workspace>,
    node: Option<NodeId>,
    texts: [TextField; 8],
    /// For new values. They are empty at first and after use.
    password: Entity<InputState>,
    passphrase: Entity<InputState>,
    /// Which of the two is on the screen.
    typing: Option<SecretKind>,
    /// A change is on its way, perhaps with a question. It holds the other end.
    busy: Weak<()>,
    _events: Vec<Subscription>,
}

/// What the window has to do.
pub enum PropertiesRequest {
    Hide,
    /// A field says what is wrong with it.
    Show,
}

impl EventEmitter<PropertiesRequest> for Properties {}

impl Properties {
    pub fn new(workspace: Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut events = vec![cx.observe_in(&workspace, window, |this, _, window, cx| {
            this.follow(window, cx);
        })];
        let texts = Field::ALL.map(|field| {
            let input = cx.new(|cx| InputState::new(window, cx));
            events.push(
                cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                    if is_left(input, event, window, cx) {
                        this.commit(field, window, cx);
                    }
                }),
            );
            TextField {
                input,
                filled: String::new(),
                opened: false,
                problem: None,
            }
        });
        let mut secret = |kind| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder(strings::TYPE_AND_ENTER)
            });
            events.push(
                cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                    if is_left(input, event, window, cx) {
                        this.save_typed(kind, window, cx);
                    }
                }),
            );
            input
        };
        let (password, passphrase) = (secret(SecretKind::Password), secret(SecretKind::Passphrase));
        Self {
            workspace,
            node: None,
            texts,
            password,
            passphrase,
            typing: None,
            busy: Weak::new(),
            _events: events,
        }
    }

    /// Another node. What was typed for the last one is written first.
    pub fn show(&mut self, node: Option<NodeId>, window: &mut Window, cx: &mut Context<Self>) {
        if self.node == node {
            return;
        }
        self.leave(window, cx);
        self.node = node;
        for field in Field::ALL {
            self.reset(field, window, cx);
        }
        cx.notify();
    }

    /// Whether the server takes its settings from the node on the screen, among others.
    pub fn counts_for(&self, server: NodeId, cx: &App) -> bool {
        let tree = &self.workspace.read(cx).document.tree;
        let mut above = std::iter::successors(Some(server), |id| tree.get(*id)?.parent);
        above.any(|id| self.node == Some(id))
    }

    fn text(&self, field: Field) -> &TextField {
        &self.texts[field as usize]
    }

    /// The document has changed. A field in which somebody types keeps its text.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in Field::ALL {
            if self.typed(field, cx).is_none() {
                self.reset(field, window, cx);
            }
        }
        cx.notify();
    }

    /// Shows what the document has.
    fn reset(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let tree = &self.workspace.read(cx).document.tree;
        let node = self.node.and_then(|id| tree.get(id));
        let text = node.and_then(|node| field.own_text(node));
        self.fill(field, text.unwrap_or_default(), false, window, cx);
        self.texts[field as usize].problem = None;
    }

    fn fill(
        &mut self,
        field: Field,
        text: String,
        opened: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = &mut self.texts[field as usize];
        entry.opened = opened;
        // It would move the cursor.
        if *entry.input.read(cx).text() != *text.as_str() {
            let text = text.clone();
            entry.input.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                if field == Field::Key {
                    // The end of the path names the file. The input does not go further than that.
                    input.set_scroll_offset(point(px(-1e6), px(0.)), cx);
                }
            });
        }
        entry.filled = text;
        cx.notify();
    }

    /// How much of the path of the key is out of sight, on the left and on the right.
    #[cfg(test)]
    pub fn hidden_of_key(&self, cx: &App) -> [gpui_kit::Pixels; 2] {
        let input = self.text(Field::Key).input.read(cx);
        let (seen, end) = (input.input_bounds(), input.text().len());
        let of = |from| input.range_to_bounds(&(from..from + 1)).unwrap();
        [
            seen.left() - of(0).left(),
            of(end - 1).right() - seen.right(),
        ]
    }

    /// How long the passwords in the fields are.
    #[cfg(test)]
    pub fn typed_secrets(&self, cx: &App) -> usize {
        let length = |input: &Entity<InputState>| input.read(cx).text().len();
        length(&self.password) + length(&self.passphrase)
    }
}

/// Enter, or the keyboard is somewhere else in this window now.
fn is_left(input: &Entity<InputState>, event: &InputEvent, window: &Window, cx: &App) -> bool {
    match event {
        InputEvent::PressEnter { .. } => true,
        // The field keeps the focus when the user goes to another program.
        InputEvent::Blur => !input.focus_handle(cx).is_focused(window),
        InputEvent::Change | InputEvent::Focus => false,
    }
}

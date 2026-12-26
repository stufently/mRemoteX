//! The password and the passphrase. Only a new one is ever in a field.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::{Context, Entity, Window};
use mrx_core::{Command, SecretKind, SecretSource, Tree};
use secrecy::SecretString;

use super::edit::make;
use super::fields::{Change, Field};
use super::{Properties, Then};
use crate::changes::{self, Make};
use crate::question::Question;
use crate::readable;
use crate::strings;
use crate::visible::visible_text;

/// What the node itself says.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OwnSecret {
    Inherited,
    Ask,
    Saved,
    /// The file with the value is lost.
    Missing,
}

fn name_of(kind: SecretKind) -> &'static str {
    match kind {
        SecretKind::Password => strings::THE_PASSWORD,
        SecretKind::Passphrase => strings::THE_PASSPHRASE,
    }
}

impl Properties {
    pub(super) fn secret_input(&self, kind: SecretKind) -> &Entity<InputState> {
        match kind {
            SecretKind::Password => &self.password,
            SecretKind::Passphrase => &self.passphrase,
        }
    }

    pub(super) fn own_secret(&self, kind: SecretKind, cx: &Context<Self>) -> OwnSecret {
        let document = &self.workspace.read(cx).document;
        let node = self.node.and_then(|id| document.tree.get(id));
        let source = node.and_then(|node| match kind {
            SecretKind::Password => node.own.password,
            SecretKind::Passphrase => node.own.passphrase,
        });
        match source {
            None => OwnSecret::Inherited,
            Some(SecretSource::Ask) => OwnSecret::Ask,
            Some(SecretSource::Saved(id)) if document.secrets.get(id).is_some() => OwnSecret::Saved,
            Some(SecretSource::Saved(_)) => OwnSecret::Missing,
        }
    }

    /// Shows the empty field for a new value.
    pub(super) fn type_secret(
        &mut self,
        kind: SecretKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.typing = Some(kind);
        let input = self.secret_input(kind).clone();
        input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// Empties the field, also what "undo" remembers of it.
    pub(super) fn forget_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typing = None;
        for input in [&self.password, &self.passphrase] {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    /// The command for what was typed. The field is empty after that.
    pub(super) fn take_typed(
        &mut self,
        kind: SecretKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Make> {
        let id = self.node?;
        let value = SecretString::from(self.secret_input(kind).read(cx).text().to_string());
        self.forget_typed(window, cx);
        if secrecy::ExposeSecret::expose_secret(&value).is_empty() {
            return None;
        }
        Some(Rc::new(move |_| {
            let value = Some(value.clone());
            Some(Command::SetSecret { id, kind, value })
        }))
    }

    /// Enter, or the user has left the field.
    pub(super) fn save_typed(
        &mut self,
        kind: SecretKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_busy() || self.typing != Some(kind) {
            return;
        }
        let login = [Field::Host, Field::Port, Field::User, Field::Key];
        let is_unsaved = login.iter().any(|field| self.typed(*field, cx).is_some());
        let Some(make) = self.take_typed(kind, window, cx) else {
            return;
        };
        if is_unsaved {
            // The user believes in the login on the screen, but this would go to the former one.
            let text = strings::secret_waits(name_of(kind));
            return window.push_notification(readable::error(text), cx);
        }
        self.run(make, None, None, window, cx);
    }

    /// Takes another source for the secret. A saved one is lost by that, so the user is asked.
    pub(super) fn choose_source(
        &mut self,
        kind: SecretKind,
        source: Option<SecretSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.forget_typed(window, cx);
        let Some(id) = self.node else {
            return;
        };
        let change = Change::own(move |own| match kind {
            SecretKind::Password => own.password = source,
            SecretKind::Passphrase => own.passphrase = source,
        });
        if self.own_secret(kind, cx) != OwnSecret::Saved {
            return self.set(change, window, cx);
        }
        self.ask_to_remove(kind, make(id, change), None, None, window, cx);
    }

    /// Asks before `make`, which drops the saved one. `place` and `then` are those of `run`.
    pub(super) fn ask_to_remove(
        &mut self,
        kind: SecretKind,
        make: Make,
        place: Option<Field>,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree: &Tree = &self.workspace.read(cx).document.tree;
        let Some(node) = self.node.and_then(|id| tree.get(id)) else {
            return;
        };
        let id = node.id;
        let question = Question {
            title: strings::remove_question(name_of(kind), &visible_text(&node.name)).into(),
            text: vec![strings::REMOVE_TEXT.into()],
            names: Vec::new(),
            agree: ("remove-agree", strings::REMOVE),
        };
        // The question takes the focus from the field, which would write its text then.
        let change = self.begin();
        let this = cx.weak_entity();
        changes::ask(
            &self.workspace,
            question,
            window,
            cx,
            move |yes, window, cx| {
                drop(change);
                let _ = this.update(cx, |this, cx| {
                    // Another node can be on the screen by now.
                    let place = place.filter(|_| this.node == Some(id));
                    if yes {
                        this.run(make, place, then, window, cx);
                    } else if let Some(field) = place {
                        this.reset(field, window, cx);
                    }
                });
            },
        );
    }
}

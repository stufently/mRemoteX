//! How the login looks: with what, the password and the passphrase. The value of a saved one is
//! not here to show.

use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::input::{Escape, Input};
use gpui_kit::component::{Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div};
use mrx_core::{AuthKind, Node, Resolved, Secret, SecretKind, SecretSource, Source};

use super::Properties;
use super::fields::{Change, sourced};
use super::secrets::OwnSecret;
use crate::strings;
use crate::tree_view::ask_to_copy;

impl Properties {
    pub(super) fn auth(&self, node: &Node, settings: &Resolved, cx: &Context<Self>) -> Div {
        let inherit = strings::inherit(node.parent.is_some());
        let choices = [
            ("prop-auth-inherit", inherit, None),
            (
                "prop-auth-password",
                strings::WITH_PASSWORD,
                Some(AuthKind::Password),
            ),
            ("prop-auth-key", strings::WITH_KEY, Some(AuthKind::KeyFile)),
        ];
        let buttons = choices.map(|(id, label, auth)| {
            Button::new(id)
                .label(label)
                .selected(node.own.auth == auth)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set(Change::own(move |own| own.auth = auth), window, cx);
                }))
        });
        let name = match settings.auth.value {
            AuthKind::Password => strings::WITH_PASSWORD,
            AuthKind::KeyFile => strings::WITH_KEY,
        };
        let tree = &self.workspace.read(cx).document.tree;
        let from = settings.auth.from;
        let group = ButtonGroup::new("prop-auth")
            .xsmall()
            .outline()
            .children(buttons);
        self.row(strings::PROPERTY_AUTH, None, cx)
            .child(group)
            .children(
                (from != Source::Own)
                    .then(|| self.value("prop-auth-value", sourced(name, from, tree), cx)),
            )
    }

    pub(super) fn secret(&self, kind: SecretKind, settings: &Resolved, cx: &Context<Self>) -> Div {
        let own = self.own_secret(kind, cx);
        let (label, ids, resolved) = match kind {
            SecretKind::Password => (
                strings::PROPERTY_PASSWORD,
                [
                    "prop-password",
                    "prop-password-inherit",
                    "prop-password-ask",
                    "prop-password-saved",
                    "prop-password-change",
                    "prop-password-remove",
                ],
                &settings.password,
            ),
            SecretKind::Passphrase => (
                strings::PROPERTY_PASSPHRASE,
                [
                    "prop-passphrase",
                    "prop-passphrase-inherit",
                    "prop-passphrase-ask",
                    "prop-passphrase-saved",
                    "prop-passphrase-change",
                    "prop-passphrase-remove",
                ],
                &settings.passphrase,
            ),
        };
        let [input, inherit, ask, saved, change, remove] = ids;
        let is_password = kind == SecretKind::Password;
        let is_typing = self.typing == Some(kind);
        let source = |id, label, source, selected| {
            Button::new(id)
                .label(label)
                .selected(selected && !is_typing)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_source(kind, source, window, cx);
                }))
        };
        let tree = &self.workspace.read(cx).document.tree;
        let node = self.node.and_then(|id| tree.get(id));
        let in_folder = node.is_some_and(|node| node.parent.is_some());
        // A passphrase is not inherited without its key.
        let asks = own == OwnSecret::Ask || (!is_password && own == OwnSecret::Inherited);
        let group = ButtonGroup::new(input)
            .xsmall()
            .outline()
            .children(is_password.then(|| {
                let label = strings::inherit(in_folder);
                source(inherit, label, None, own == OwnSecret::Inherited)
            }))
            .child(source(
                ask,
                strings::ASK_EVERY_TIME,
                Some(SecretSource::Ask),
                asks,
            ))
            .child(
                Button::new(saved)
                    .label(strings::SAVED)
                    .selected(own == OwnSecret::Saved || is_typing)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if own != OwnSecret::Saved {
                            this.type_secret(kind, window, cx);
                        }
                    })),
            );
        let is_there = match resolved.value {
            Secret::Saved(id) => self.workspace.read(cx).document.secrets.get(id).is_some(),
            Secret::Ask => false,
        };
        let state = match (own, resolved.value) {
            (OwnSecret::Missing, _) => Some(strings::SAVED_IS_MISSING.to_owned()),
            (OwnSecret::Inherited, value) if is_password => {
                let value = match value {
                    Secret::Ask => strings::ASK_EVERY_TIME,
                    Secret::Saved(_) if is_there => strings::SAVED,
                    Secret::Saved(_) => strings::SAVED_IS_MISSING,
                };
                Some(sourced(value, resolved.from, tree))
            }
            (OwnSecret::Saved, _) => Some(strings::SAVED.to_owned()),
            (OwnSecret::Ask | OwnSecret::Inherited, _) => None,
        };
        let button = |id, label| Button::new(id).xsmall().label(label);
        let is_saved = own == OwnSecret::Saved;
        let buttons = h_flex()
            .flex_wrap()
            .gap_1()
            .children(is_saved.then(|| {
                button(change, strings::CHANGE_SECRET).on_click(
                    cx.listener(move |this, _, window, cx| this.type_secret(kind, window, cx)),
                )
            }))
            .children((is_password && is_there).then(|| {
                button("prop-password-copy", strings::COPY_PASSWORD).on_click(cx.listener(
                    |this, _, window, cx| {
                        if let Some(id) = this.node {
                            ask_to_copy(&this.workspace, id, window, cx);
                        }
                    },
                ))
            }))
            .children(is_saved.then(|| {
                button(remove, strings::REMOVE).on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_source(kind, Some(SecretSource::Ask), window, cx);
                }))
            }));
        self.row(label, None, cx)
            .child(group)
            .children(
                state
                    .filter(|_| is_saved || !is_typing)
                    .map(|state| self.value(input, state, cx)),
            )
            .children(is_typing.then(|| {
                div()
                    .on_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.forget_typed(window, cx);
                    }))
                    .child(
                        Input::new(self.secret_input(kind))
                            .id(input)
                            .small()
                            .aria_label(label),
                    )
            }))
            .child(buttons)
    }
}

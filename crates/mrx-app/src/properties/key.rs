//! The key files: choosing one, and giving one up.

use std::path::PathBuf;

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Stateful, Window, div};
use mrx_core::{Command, Node, NodeId, Resolved, SecretKind};

use super::Properties;
use super::edit::make;
use super::fields::{Change, Field, login_with_key, other_keys, remove_key};
use super::secrets::OwnSecret;
use crate::changes::Make;
use crate::choose_file::{Wanted, choose_file, find_private_key};
use crate::visible::visible_text;
use crate::{readable, strings};

/// How many keys the list shows: one out of a file can be of any length.
const SHOWN_KEYS: usize = 50;

/// The node logs in with this key, and so does what inherits from it. Of its own keys the first one
/// goes, with its passphrase.
pub fn use_key(id: NodeId, path: PathBuf) -> Make {
    make(id, login_with_key(path))
}

impl Properties {
    /// Whether a saved passphrase would go with this change.
    pub(super) fn drops_passphrase(&self, make: &Make, cx: &Context<Self>) -> bool {
        let is_saved = self.own_secret(SecretKind::Passphrase, cx) == OwnSecret::Saved;
        let command = make(&self.workspace.read(cx).document);
        is_saved
            && matches!(command, Some(Command::SetProps { props, .. }) if props.passphrase.is_none())
    }

    /// The keys after the first one, with buttons if they are its own. None: there are no others.
    pub(super) fn other_keys(
        &self,
        node: &Node,
        settings: &Resolved,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let is_own = node.own.key_files.is_some();
        // The key that is typed now takes the place of all inherited ones.
        if !is_own && self.text(Field::Key).opened {
            return None;
        }
        let keys = other_keys(&settings.key_files.value);
        if keys.is_empty() {
            return None;
        }
        let rows = keys
            .iter()
            .take(SHOWN_KEYS)
            .enumerate()
            .map(|(index, path)| {
                let (path, shown) = (path.to_path_buf(), visible_text(&path.to_string_lossy()));
                // The first one is in the field.
                let number = index + 2;
                let remove = is_own.then(|| {
                    Button::new(("key-remove", index))
                        .xsmall()
                        .label(strings::REMOVE)
                        .accessibility_label(strings::remove_key(number, &shown))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.give_up_key(path.clone(), window, cx);
                        }))
                });
                h_flex()
                    .gap_1()
                    .child(
                        Label::new(strings::other_key(number, &shown))
                            .id(("other-key", index))
                            .flex_1()
                            .min_w_0()
                            .text_sm(),
                    )
                    .children(remove)
            });
        let note = |id, text: String| {
            let muted = cx.theme().muted_foreground;
            Label::new(text).id(id).text_xs().text_color(muted)
        };
        let more = keys.len().saturating_sub(SHOWN_KEYS);
        let more = (more > 0).then(|| note("more-keys", strings::more_keys(more)));
        let title = note("other-keys", strings::OTHER_KEYS.to_owned());
        Some(v_flex().gap_1().child(title).children(rows).children(more))
    }

    fn give_up_key(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // Perhaps with a question about what was typed in the field.
        if self.is_busy() {
            return;
        }
        if let Some(id) = self.node {
            self.change(make(id, remove_key(path)), None, None, window, cx);
        }
    }

    /// The window of the system for choosing a file.
    pub(super) fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.node else {
            return;
        };
        choose_file(
            Wanted::Key,
            window,
            cx,
            move |this, chosen, window, cx| match chosen {
                // The user can have gone to another node meanwhile.
                Ok(path) if this.node == Some(id) => this.take_key(id, path, window, cx),
                Ok(_) => {}
                Err(problem) => this.show_problem(Field::Key, problem.into(), cx),
            },
        );
    }

    /// The keys of the node, and what is in the field or about to be.
    fn key_now(&self, cx: &App) -> (Option<Vec<PathBuf>>, String, bool) {
        let tree = &self.workspace.read(cx).document.tree;
        let node = self.node.and_then(|id| tree.get(id));
        let keys = node.and_then(|node| node.own.key_files.clone());
        let field = self.text(Field::Key);
        (keys, field.input.read(cx).text().to_string(), field.opened)
    }

    /// The place of a text, with all of the path of a key under the pointer.
    pub(super) fn with_path(&self, field: Field, text: &str) -> Stateful<Div> {
        let path = (field == Field::Key && !text.is_empty()).then(|| visible_text(text));
        div()
            .id((field.ids().input, 2_usize))
            .flex_1()
            .min_w_0()
            .when_some(path, |this, path| {
                this.tooltip(readable::whole_text(path.into()))
            })
    }

    /// A file that was chosen for this node.
    pub fn take_key(
        &mut self,
        id: NodeId,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seen = self.key_now(cx);
        find_private_key(path, window, cx, move |this, path, window, cx| {
            // What the user has done since then counts more.
            if this.node == Some(id) && this.key_now(cx) == seen {
                this.reset(Field::Key, window, cx);
                let change = make(id, Change::Key(path));
                this.change(change, Some(Field::Key), None, window, cx);
            }
        });
    }
}

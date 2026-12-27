//! The key files: choosing one, and giving one up.

use std::path::PathBuf;

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, PathPromptOptions, Window};
use mrx_core::{Command, Node, SecretKind};

use super::Properties;
use super::edit::make;
use super::fields::{Field, first_key, other_keys, remove_key};
use super::secrets::OwnSecret;
use crate::changes::Make;
use crate::strings;
use crate::visible::visible_text;

impl Properties {
    /// Whether a saved passphrase would go with this change.
    pub(super) fn drops_passphrase(&self, make: &Make, cx: &Context<Self>) -> bool {
        let is_saved = self.own_secret(SecretKind::Passphrase, cx) == OwnSecret::Saved;
        let command = make(&self.workspace.read(cx).document);
        is_saved
            && matches!(command, Some(Command::SetProps { props, .. }) if props.passphrase.is_none())
    }

    /// The keys after the one in the field. None: there are no others.
    pub(super) fn other_keys(&self, node: &Node, cx: &Context<Self>) -> Option<Div> {
        let keys = other_keys(node.own.key_files.as_deref()?);
        if keys.is_empty() {
            return None;
        }
        let rows = keys.into_iter().enumerate().map(|(index, path)| {
            let (path, shown) = (path.clone(), visible_text(&path.to_string_lossy()));
            h_flex()
                .gap_1()
                .child(
                    Label::new(shown.clone())
                        .id(("other-key", index))
                        .flex_1()
                        .min_w_0()
                        .text_sm(),
                )
                .child(
                    Button::new(("key-remove", index))
                        .xsmall()
                        .label(strings::REMOVE)
                        .accessibility_label(strings::remove_key(&shown))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.give_up_key(path.clone(), window, cx);
                        })),
                )
        });
        let title = Label::new(strings::OTHER_KEYS)
            .id("other-keys")
            .text_xs()
            .text_color(cx.theme().muted_foreground);
        Some(v_flex().gap_1().child(title).children(rows))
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
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update_in(cx, |this, window, cx| match chosen {
                Ok(Ok(Some(paths))) => {
                    // The user can have gone to another node meanwhile.
                    if let Some(path) = paths.into_iter().next()
                        && this.node == Some(id)
                    {
                        this.reset(Field::Key, window, cx);
                        let change = make(id, first_key(path));
                        this.change(change, Some(Field::Key), None, window, cx);
                    }
                }
                Ok(Err(_)) => {
                    this.show_problem(Field::Key, strings::NO_FILE_DIALOG.into(), cx);
                }
                // Cancelled.
                Ok(Ok(None)) | Err(_) => {}
            });
        })
        .detach();
    }
}

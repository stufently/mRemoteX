//! The key file: choosing one, and giving it up.

use std::path::PathBuf;

use gpui_kit::{Context, PathPromptOptions, Window};
use mrx_core::SecretKind;

use super::Properties;
use super::edit::make;
use super::fields::{Field, key_file};
use super::secrets::OwnSecret;
use crate::strings;

impl Properties {
    /// Another key or none. The passphrase goes with the old one.
    pub(super) fn inherit_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_passphrase(cx) {
            self.change_key(None, window, cx);
        } else {
            self.inherit(Field::Key, window, cx);
        }
    }

    pub(super) fn has_passphrase(&self, cx: &Context<Self>) -> bool {
        self.own_secret(SecretKind::Passphrase, cx) == OwnSecret::Saved
    }

    fn change_key(&mut self, key: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.node else {
            return;
        };
        let make = make(id, key_file(key));
        if self.has_passphrase(cx) {
            let place = Some(Field::Key);
            self.ask_to_remove(SecretKind::Passphrase, make, place, None, window, cx);
        } else {
            self.run(make, None, None, window, cx);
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
                        this.change_key(Some(path), window, cx);
                    }
                }
                Ok(Err(_)) => {
                    this.problem = Some((Field::Key, strings::NO_FILE_DIALOG.into()));
                    cx.notify();
                }
                // Cancelled.
                Ok(Ok(None)) | Err(_) => {}
            });
        })
        .detach();
    }
}

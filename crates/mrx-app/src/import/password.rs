//! The password that opens a file of mRemoteNG.

use gpui_kit::{Context, Window};
use secrecy::SecretString;

use super::ImportWindow;
use super::reading::{Unlocked, Vault, on_thread, unlock};
use super::state::{Busy, Step};
use crate::strings;

impl ImportWindow {
    /// The field is on the screen.
    pub(super) fn needs_password(&self) -> bool {
        match &self.step {
            Step::Locked(_) => true,
            Step::Preview(preview) => {
                let vault = preview.vault.as_ref();
                self.with_passwords
                    && !preview.has_passwords
                    && vault.is_some_and(|vault| vault.is_protected && vault.key.is_none())
            }
            Step::NoFile | Step::Broken(_) | Step::Done(_) => false,
        }
    }

    pub(super) fn focus_password(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.password
            .update(cx, |field, cx| field.focus(window, cx));
    }

    /// Also what "undo" remembers.
    pub(super) fn clear_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.password_problem = None;
        self.password
            .update(cx, |field, cx| field.set_value("", window, cx));
    }

    /// The password leaves the field at once, whether it is right or not.
    pub(super) fn try_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || !self.needs_password() {
            return;
        }
        let file = match &self.step {
            Step::Locked(file) => Some(file.clone()),
            Step::Preview(preview) => preview.vault.as_ref().map(|vault| vault.file.clone()),
            _ => None,
        };
        let Some(file) = file else {
            return;
        };
        if self.password.read(cx).text().len() == 0 {
            return self.focus_password(window, cx);
        }
        // The preview of a file that is encrypted as a whole is there already the second time.
        let wants_contents = matches!(self.step, Step::Locked(_));
        let password = SecretString::from(self.password.read(cx).text().to_string());
        self.clear_password(window, cx);
        let unlocked = on_thread(move || (unlock(&file, &password, wants_contents), file));
        let task = self.wait_for(
            unlocked,
            |this, unlocked, window, cx| match unlocked {
                Some((Unlocked::Open(key, Some(contents)), file)) => {
                    let vault = Vault {
                        file,
                        is_protected: true,
                        key: Some(key),
                    };
                    this.preview(contents, Some(vault), cx);
                }
                Some((Unlocked::Open(key, None), _)) => {
                    if let Step::Preview(preview) = &mut this.step
                        && let Some(vault) = &mut preview.vault
                    {
                        vault.key = Some(key);
                    }
                    this.read_passwords(window, cx);
                }
                Some((Unlocked::Wrong, _)) => {
                    this.password_problem = Some(strings::WRONG_MREMOTENG_PASSWORD);
                    this.focus_password(window, cx);
                }
                Some((Unlocked::Failed(error), _)) => {
                    this.step = Step::Broken(strings::read_error(error).into());
                }
                None => this.step = Step::Broken(strings::IMPORT_BROKE.into()),
            },
            window,
            cx,
        );
        self.begin(Busy::Key, task, cx);
    }
}

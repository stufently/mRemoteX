//! The master password of the open data. It is changed on the thread of the saver, after all
//! saves that were sent before.

use gpui_kit::{Context, EventEmitter};
use mrx_store::{Part, Warning};
use tokio::sync::oneshot;

use super::{Trouble, Workspace};
use crate::saver::{Changed, ExtraInfo, MasterChange, NotChanged, NotSaved};
use crate::strings;

/// A change has come to its end. `warnings`: there is something to read about it.
pub struct MasterChanged {
    pub result: Result<(), NotChanged>,
    pub warnings: bool,
    /// See `Changed::still_open`. The window has a line about them, too.
    pub still_open: Vec<String>,
}

impl EventEmitter<MasterChanged> for Workspace {}

impl Workspace {
    pub fn has_master_password(&self) -> bool {
        self.master_password
    }

    pub fn is_changing_master(&self) -> bool {
        self.changing_master
    }

    /// The files that a person has to know about before a change.
    pub fn extra_files(&self) -> oneshot::Receiver<Result<ExtraInfo, String>> {
        self.saver.extra_files()
    }

    /// Does nothing while another change is on its way. The end is a `MasterChanged`.
    pub fn change_master(&mut self, change: MasterChange, cx: &mut Context<Self>) {
        if self.changing_master {
            return;
        }
        self.changing_master = true;
        // It counts as a save, so closing the window waits for it.
        self.waiting += 1;
        self.sent += 1;
        let number = self.sent;
        let answer = self.saver.change_master(self.saved_first(), change);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let changed = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.waiting -= 1;
                let is_newest = number > this.done;
                this.done = this.done.max(number);
                this.changing_master = false;
                this.master_has_changed(changed.ok(), is_newest, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The master password encrypts what was saved last: everything that this window can
    /// change belongs here.
    fn saved_first(&self) -> Vec<Part> {
        vec![
            self.connections(),
            Part::Session(self.document.session.clone()),
        ]
    }

    pub(super) fn connections(&self) -> Part {
        Part::Connections {
            tree: self.document.tree.clone(),
            secrets: self.document.secrets.clone(),
        }
    }

    /// None: the thread has died.
    fn master_has_changed(
        &mut self,
        changed: Option<Changed>,
        is_newest: bool,
        cx: &mut Context<Self>,
    ) {
        let was_on = self.master_password;
        let (result, still_open) = match changed {
            Some(changed) => {
                self.master_password = changed.is_on;
                (changed.result, changed.still_open)
            }
            None => {
                let broke = NotSaved::Failed(strings::SAVING_BROKE.into());
                (Err(NotChanged::DocumentNotSaved(broke)), Vec::new())
            }
        };
        // The document was saved on the way. A later save knows better.
        if is_newest {
            self.set_unsaved(match &result {
                Err(NotChanged::DocumentNotSaved(reason)) => Err(reason.clone()),
                _ => Ok(()),
            });
            self.forget_deleted(cx);
        }
        if let Err(NotChanged::Store(
            reason @ (NotSaved::Outside { .. } | NotSaved::RestartNeeded),
        )) = &result
        {
            // It has the buttons that lead further.
            self.master = Some(Trouble::of_master(reason.clone()));
        } else if result.is_ok() {
            self.master = None;
            let is_on = self.master_password;
            self.warnings
                .retain(|warning| is_still_true(warning, was_on, is_on));
        }
        if !still_open.is_empty() {
            // What the last try has left is all that is left.
            let is_old = |warning: &Warning| matches!(warning, Warning::StillOpen(_));
            self.warnings.retain(|warning| !is_old(warning));
            self.warn(vec![Warning::StillOpen(still_open.clone())]);
        }
        let warnings = result.as_ref().is_ok_and(|warnings| !warnings.is_empty());
        let result = result.map(|warnings| self.warn(warnings));
        cx.emit(MasterChanged {
            result,
            warnings,
            still_open,
        });
    }
}

/// After a change that has worked. What it could not delete comes with its own warnings.
fn is_still_true(warning: &Warning, was_on: bool, is_on: bool) -> bool {
    let is_other_password = was_on && is_on;
    let of_vault = |name: &str| name.starts_with("vault.mrx");
    match warning {
        // A change needs all passwords and encrypts them again.
        Warning::SecretsUnreadable => false,
        // Turning on deletes these files, and after turning off they are the data.
        Warning::OpenFileLeft(_) | Warning::StillOpen(_) => is_other_password,
        Warning::OldPasswordLeft(name) => {
            // Turning on and off leave only the vaults under other names alone.
            let own = ["vault.mrx.new", "vault.mrx.bak", "vault.mrx.bak.new"];
            let is_own = own.contains(&name.as_str()) || is_from_before_an_update(name);
            !is_other_password && !is_own
        }
        // Written again, or deleted together with what it belongs to.
        Warning::NotDeleted(name) if of_vault(name) => {
            let is_replaced = name == "vault.mrx.new" || is_from_before_an_update(name);
            !was_on && is_on && !is_replaced
        }
        Warning::NotDeleted(_) => is_other_password,
        Warning::SecretMissing(..)
        | Warning::LinkRemoved(_)
        | Warning::SettingsDamaged
        | Warning::SettingsNewer
        | Warning::SettingsUnreadable(_) => true,
    }
}

/// "vault.mrx.v1", "vault.mrx.v2.new" and so on.
fn is_from_before_an_update(name: &str) -> bool {
    let number = name.strip_prefix("vault.mrx.v").unwrap_or_default();
    let number = number.strip_suffix(".new").unwrap_or(number);
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

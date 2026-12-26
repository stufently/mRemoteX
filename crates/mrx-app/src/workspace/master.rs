//! The master password of the open data. It is changed on the thread of the saver, after all
//! saves that were sent before.

use gpui_kit::{Context, EventEmitter};
use mrx_store::Part;
use tokio::sync::oneshot;

use super::{Trouble, Workspace};
use crate::saver::{Changed, ExtraInfo, MasterChange, NotChanged, NotSaved};
use crate::strings;

/// A change has come to its end. `warnings`: there is something to read about it.
pub struct MasterChanged {
    pub result: Result<(), NotChanged>,
    pub warnings: bool,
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
        vec![self.connections()]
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
        let result = match changed {
            Some(changed) => {
                self.master_password = changed.is_on;
                changed.result
            }
            None => Err(NotChanged::DocumentNotSaved(NotSaved::Failed(
                strings::SAVING_BROKE.into(),
            ))),
        };
        // The document was saved on the way. A later save knows better.
        if is_newest {
            self.set_unsaved(match &result {
                Err(NotChanged::DocumentNotSaved(reason)) => Err(reason.clone()),
                _ => Ok(()),
            });
        }
        if let Err(NotChanged::Store(
            reason @ (NotSaved::Outside { .. } | NotSaved::RestartNeeded),
        )) = &result
        {
            // It has the buttons that lead further.
            self.master = Some(Trouble::of_master(reason.clone()));
        } else if result.is_ok() {
            self.master = None;
        }
        let warnings = result.as_ref().is_ok_and(|warnings| !warnings.is_empty());
        let result = result.map(|warnings| self.warn(warnings));
        cx.emit(MasterChanged { result, warnings });
    }
}

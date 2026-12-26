//! What a person can do about a file that cannot be saved.

use gpui_kit::Context;
use mrx_store::{DataFile, Warning};

use super::{Trouble, Workspace};
use crate::saver::NotSaved;

impl Workspace {
    /// Saves over the version of another program, which stays under another name.
    pub fn keep_mine(&mut self, file: DataFile, cx: &mut Context<Self>) {
        if self.is_saving() {
            return;
        }
        let kept = self.saver.keep_mine(file);
        let sent = self.sent;
        self.wait_for(kept, cx, move |this, kept, cx| {
            let of_file = |trouble: &Trouble| {
                matches!(&trouble.reason, NotSaved::Outside { file: other, .. } if *other == file)
            };
            if this.keys.as_ref().is_some_and(of_file) {
                this.has_failed |= kept.is_err();
                this.keys = kept.clone().err().map(Trouble::of_keys);
            }
            if this.master.as_ref().is_some_and(of_file) {
                this.has_failed |= kept.is_err();
                this.master = kept.clone().err().map(Trouble::of_master);
            }
            match kept {
                Ok(()) if this.unsaved.is_some() => this.save(cx),
                // A save that came later knows better.
                Err(_) if this.unsaved.is_some() && this.done <= sent => this.set_unsaved(kept),
                _ => {}
            }
        });
    }

    /// Only after `Warning::SecretsUnreadable`, and only if a person wants it.
    pub fn start_new_secrets(&mut self, cx: &mut Context<Self>) {
        if self.is_saving() {
            return;
        }
        let done = self.saver.new_secrets();
        self.wait_for(done, cx, |this, done, cx| match done {
            Ok(()) => {
                let unreadable = |warning: &Warning| *warning == Warning::SecretsUnreadable;
                this.warnings.retain(|warning| !unreadable(warning));
                this.secrets = None;
                if this.unsaved.is_some() {
                    this.save(cx);
                }
            }
            Err(reason) => {
                this.has_failed = true;
                this.secrets = Some(Trouble::of_new_secrets(reason));
            }
        });
    }
}

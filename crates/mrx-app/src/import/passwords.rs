//! The saved passwords in a file of mRemoteNG.

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, Window};
use mrx_import::Contents;

use super::ImportWindow;
use super::progress::Progress;
use super::reading::on_thread;
use super::state::{Busy, Step};
use super::work::{Stop, Work};
use crate::double_click::Shown;
use crate::strings;

/// What comes back from the thread.
struct Read {
    contents: Contents,
    /// All of them were tried.
    is_whole: bool,
}

impl ImportWindow {
    /// The box was clicked. Without the tick no password stays here, and nothing that opens one.
    pub(super) fn want_passwords(
        &mut self,
        wanted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.busy, Some(Busy::Stopping | Busy::Saving | Busy::File)) {
            return;
        }
        self.with_passwords = wanted;
        self.problem = None;
        self.clear_password(window, cx);
        cx.notify();
        if wanted {
            return match self.needs_password() {
                true => self.focus_password(window, cx),
                false => self.read_passwords(window, cx),
            };
        }
        self.forget_key();
        if let Some(Busy::Passwords(..)) = self.busy {
            // The list comes back from the thread.
            if let Some(work) = &self.work {
                work.stop.now();
            }
            self.busy = Some(Busy::Stopping);
            return;
        }
        // A password that is being tried does not matter any more.
        self.work = None;
        self.busy = None;
        self.drop_passwords(cx);
    }

    fn forget_key(&mut self) {
        if let Step::Preview(preview) = &mut self.step
            && let Some(vault) = &mut preview.vault
        {
            vault.key = None;
        }
    }

    fn drop_passwords(&mut self, cx: &mut Context<Self>) {
        self.with_passwords = false;
        if let Step::Preview(preview) = &mut self.step {
            preview.has_passwords = false;
            if let Some(contents) = &mut preview.contents {
                contents.forget_passwords();
            }
        }
        self.make_plan(cx);
    }

    pub(super) fn read_passwords(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Step::Preview(preview) = &mut self.step else {
            return;
        };
        let Some((vault, mut contents)) = preview.vault.as_ref().zip(preview.contents.take())
        else {
            return;
        };
        let (file, key) = (vault.file.clone(), vault.key.clone());
        let all = contents.passwords.len();
        let stop = Stop::default();
        let is_stopped = stop.is_wanted();
        let (progress, mut news) = Progress::new(all, Instant::now());
        let read = on_thread(move || {
            let key = key.or_else(|| file.key(None).ok().map(Arc::new));
            let go_on = |done, all| {
                progress.tell(done, all, Instant::now());
                !is_stopped()
            };
            let is_whole = key
                .as_ref()
                .is_some_and(|key| contents.read_passwords(key, &go_on).is_ok());
            Read { contents, is_whole }
        });
        let end = self.wait_for(read, Self::passwords_read, window, cx);
        let progress = cx.spawn(async move |this, cx| {
            while news.changed().await.is_ok() {
                let (done, all) = *news.borrow_and_update();
                let told = this.update(cx, |this, cx| {
                    if let Some(Busy::Passwords(..)) = this.busy {
                        this.busy = Some(Busy::Passwords(done, all));
                        cx.notify();
                    }
                });
                if told.is_err() {
                    break;
                }
            }
        });
        self.work = Some(Work::new(stop, vec![end, progress]));
        self.busy = Some(Busy::Passwords(0, all));
        cx.notify();
    }

    fn passwords_read(&mut self, read: Option<Read>, _: &mut Window, cx: &mut Context<Self>) {
        let (Some(read), Step::Preview(preview)) = (read, &mut self.step) else {
            self.step = Step::Broken(strings::IMPORT_BROKE.into());
            return;
        };
        preview.contents = Some(read.contents);
        // The user can have changed their mind right at the end.
        if !read.is_whole || !self.with_passwords {
            return self.drop_passwords(cx);
        }
        preview.has_passwords = true;
        self.forget_key();
        self.shown = Shown::now();
        self.make_plan(cx);
    }
}

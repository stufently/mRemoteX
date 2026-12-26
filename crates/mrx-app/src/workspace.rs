//! The open data: the only way to change it, and what has become of the saves.

mod news;
mod trouble;

use gpui_kit::{Context, SharedString, Task};
use mrx_core::{Command, CommandError, Document, LoginChange, NodeId};
use mrx_store::{DataFile, Part, Warning};
use tokio::sync::{mpsc, oneshot};

use crate::saver::{News, NotSaved, Saved, Saver};
use crate::strings;
pub use trouble::Trouble;

pub struct Workspace {
    /// To read. Its host keys are not here: the host key store has them.
    pub document: Document,
    pub warnings: Vec<Warning>,
    saver: Saver,
    /// Jobs without an answer.
    waiting: usize,
    /// How many saves of the document were sent, and the last one that has an answer.
    sent: u64,
    done: u64,
    /// The last save of the document has failed. Goes when one works.
    unsaved: Option<Trouble>,
    /// A new key of a server was not saved. It is not trusted then, so nothing is lost.
    keys: Option<Trouble>,
    /// The start of new saved passwords has failed.
    secrets: Option<Trouble>,
    /// "Keep mine" or the start of new saved passwords has failed since somebody
    /// has set this back.
    pub has_failed: bool,
    /// Why the last answer before the data was open has failed.
    pub note: Option<SharedString>,
    _news: Task<()>,
}

impl Workspace {
    pub fn new(
        document: Document,
        warnings: Vec<Warning>,
        saver: Saver,
        mut news: mpsc::UnboundedReceiver<News>,
        cx: &mut Context<Self>,
    ) -> Self {
        let listen = cx.spawn(async move |this, cx| {
            while let Some(news) = news.recv().await {
                if this.update(cx, |this, cx| this.on_news(news, cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            document,
            warnings,
            saver,
            waiting: 0,
            sent: 0,
            done: 0,
            unsaved: None,
            keys: None,
            secrets: None,
            has_failed: false,
            note: None,
            _news: listen,
        }
    }

    /// The only way to change the document: the command first, then the save. After an error
    /// nothing has changed.
    #[cfg_attr(not(test), expect(dead_code, reason = "the tree of task 13 uses it"))]
    pub fn run(
        &mut self,
        command: Command,
        logins: LoginChange,
        cx: &mut Context<Self>,
    ) -> Result<Option<NodeId>, CommandError> {
        let created = self.document.apply(command, logins)?;
        self.save(cx);
        Ok(created)
    }

    /// Why the last changes are only in memory.
    pub fn unsaved(&self) -> Option<&SharedString> {
        self.unsaved.as_ref().map(|trouble| &trouble.text)
    }

    /// Everything that a person has to do something about, the document first.
    pub fn troubles(&self) -> impl Iterator<Item = &Trouble> {
        self.unsaved.iter().chain(&self.keys).chain(&self.secrets)
    }

    pub fn is_saving(&self) -> bool {
        self.waiting > 0
    }

    pub fn is_saved(&self) -> bool {
        !self.is_saving() && self.unsaved.is_none()
    }

    /// Saves the whole document. Every save waits its turn, so the last state wins, and each
    /// has its passwords.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let saved = self.saver.save(Part::Connections {
            tree: self.document.tree.clone(),
            secrets: self.document.secrets.clone(),
        });
        self.sent += 1;
        let number = self.sent;
        self.wait_for(saved, cx, move |this, saved, _| {
            // The tasks can run in another order than the jobs.
            if number > this.done {
                this.done = number;
                this.set_unsaved(saved);
            }
        });
    }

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
            this.has_failed |= kept.is_err();
            if this.keys.as_ref().is_some_and(of_file) {
                this.keys = kept.clone().err().map(Trouble::of_keys);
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

    /// The user has read these.
    pub fn dismiss(&mut self, read: &[Warning], cx: &mut Context<Self>) {
        self.warnings.retain(|warning| !read.contains(warning));
        cx.notify();
    }

    pub fn abandon(&self) {
        self.saver.abandon();
    }

    pub fn restart(&self) {
        self.saver.restart();
    }

    fn wait_for(
        &mut self,
        answer: oneshot::Receiver<Saved>,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Saved, &mut Context<Self>) + 'static,
    ) {
        self.waiting += 1;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let broke = |_| Err(NotSaved::Failed(strings::SAVING_BROKE.into()));
            let saved = answer.await.unwrap_or_else(broke);
            let _ = this.update(cx, |this, cx| {
                this.waiting -= 1;
                then(this, saved, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn set_unsaved(&mut self, saved: Saved) {
        self.unsaved = saved.err().map(|reason| {
            if reason == NotSaved::SecretsUnreadable {
                // It has the button that helps.
                self.warn(vec![Warning::SecretsUnreadable]);
            }
            Trouble::of_document(reason)
        });
    }
}

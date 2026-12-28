//! The open data: the only way to change it, and what has become of the saves.

pub mod copying;
mod master;
mod news;
mod repair;
mod session;
mod take_back;
mod trouble;

use std::rc::Rc;

use gpui_kit::{Context, SharedString, Task, WeakEntity};
use mrx_core::{Command, CommandError, Document, LoginChange, NodeId};
use mrx_store::Warning;
use tokio::sync::{mpsc, oneshot};

use crate::changes::Questions;
use crate::import::ImportWindow;
use crate::password_clipboard::PasswordClipboard;
use crate::saver::{News, NotSaved, Saved, Saver};
use crate::strings;
use copying::Copying;
pub use copying::{LeftBehind, NotCleared};
pub use master::MasterChanged;
use session::{Session, retain_known};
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
    /// A change of the master password has failed.
    master: Option<Trouble>,
    master_password: bool,
    /// The thread of the saver is working on it.
    changing_master: bool,
    /// "Keep mine" or the start of new saved passwords has failed since somebody
    /// has set this back.
    pub has_failed: bool,
    /// Why the last answer before the data was open has failed.
    pub note: Option<SharedString>,
    pub questions: Questions,
    /// The one that is open or was the last.
    pub import: WeakEntity<ImportWindow>,
    copying: Copying,
    session: Session,
    _news: Task<()>,
}

impl Workspace {
    pub fn new(
        mut document: Document,
        warnings: Vec<Warning>,
        master_password: bool,
        saver: Saver,
        mut news: mpsc::UnboundedReceiver<News>,
        clipboard: Rc<dyn PasswordClipboard>,
        cx: &mut Context<Self>,
    ) -> Self {
        let listen = cx.spawn(async move |this, cx| {
            while let Some(news) = news.recv().await {
                if this.update(cx, |this, cx| this.on_news(news, cx)).is_err() {
                    break;
                }
            }
        });
        let session = Session::new(&document.session);
        // The program can have ended before it saved them without what was deleted.
        retain_known(&mut document);
        Self {
            session,
            document,
            warnings,
            saver,
            waiting: 0,
            sent: 0,
            done: 0,
            unsaved: None,
            keys: None,
            secrets: None,
            master: None,
            master_password,
            changing_master: false,
            has_failed: false,
            note: None,
            questions: Questions::default(),
            import: WeakEntity::new_invalid(),
            copying: Copying::new(clipboard),
            _news: listen,
        }
    }

    /// The only way to change the document: the command first, then the save. After an error
    /// nothing has changed.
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
        let others = self.keys.iter().chain(&self.secrets).chain(&self.master);
        self.unsaved.iter().chain(others)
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
        let saved = self.saver.save(self.connections());
        self.sent += 1;
        let number = self.sent;
        self.wait_for(saved, cx, move |this, saved, cx| {
            // The tasks can run in another order than the jobs.
            if number > this.done {
                this.done = number;
                this.set_unsaved(saved);
                this.forget_deleted(cx);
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

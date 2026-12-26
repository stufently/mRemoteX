//! The window before its data is open: the wait for the disk, the master password, and the
//! questions about files that are not as expected. Nothing here names a server.

#[cfg(test)]
mod for_tests;
mod question;
mod view;

use std::cell::Cell;
use std::path::PathBuf;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, FocusHandle, SharedString, Subscription, Window};
use mrx_store::OpenError;
use secrecy::{ExposeSecret as _, SecretString};
use tokio::sync::{mpsc, oneshot};

use crate::double_click::Shown;
use crate::saver::{Answer, Found, News, Open, Saver, Step};
use crate::start::First;
use crate::strings;
use question::Question;

pub enum StartScreen {
    /// The thread of the saver reads the folder or carries out an answer.
    Loading,
    Locked {
        wrong: bool,
        /// The password is being checked.
        busy: bool,
    },
    /// A problem, a conflict, or the reason why the program stops here.
    Question(Question),
}

pub struct Unlock {
    folder: PathBuf,
    saver: Option<(Saver, mpsc::UnboundedReceiver<News>)>,
    show_copy: fn(u32) -> bool,
    pub screen: StartScreen,
    /// Why the last answer has not led further.
    note: Option<SharedString>,
    password: Entity<InputState>,
    /// The button that changes nothing. It has the keyboard when a question comes.
    refusal: FocusHandle,
    shown: Shown,
    _enter: Subscription,
}

type OpenData = (Box<Open>, Saver, mpsc::UnboundedReceiver<News>);

/// The data is open. This view is not needed any more. An event is only lent to those who
/// get it, so the first one takes the data out.
pub struct Opened(Cell<Option<OpenData>>);

impl Opened {
    pub fn take(&self) -> Option<OpenData> {
        self.0.take()
    }
}

impl EventEmitter<Opened> for Unlock {}

impl Unlock {
    pub fn new(
        folder: PathBuf,
        saver: Option<(Saver, mpsc::UnboundedReceiver<News>)>,
        show_copy: fn(u32) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let enter = cx.subscribe_in(&password, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.unlock(window, cx);
            }
        });
        Self {
            folder,
            saver,
            show_copy,
            screen: StartScreen::Loading,
            note: None,
            password,
            refusal: cx.focus_handle(),
            shown: Shown::now(),
            _enter: enter,
        }
    }

    /// Once somebody listens to this view.
    pub fn begin(&mut self, first: First, window: &mut Window, cx: &mut Context<Self>) {
        match first {
            First::Known(step) => self.show(step, window, cx),
            First::Reading(step) => self.wait_for(step, window, cx),
        }
    }

    /// The password leaves the field at once, whether it is right or not.
    pub fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let StartScreen::Locked { wrong, busy: false } = self.screen else {
            return;
        };
        let password = SecretString::from(self.password.read(cx).text().to_string());
        self.password
            .update(cx, |field, cx| field.set_value("", window, cx));
        if password.expose_secret().is_empty() {
            return;
        }
        self.screen = StartScreen::Locked { wrong, busy: true };
        self.send(Answer::Unlock(password), window, cx);
    }

    fn forgot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let StartScreen::Locked { busy: false, .. } = self.screen {
            self.screen = StartScreen::Loading;
            self.send(Answer::AskToStartOver, window, cx);
        }
    }

    fn send(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        self.note = None;
        if let Some((saver, _)) = &self.saver {
            let step = saver.answer(answer);
            self.wait_for(step, window, cx);
        }
        cx.notify();
    }

    fn wait_for(
        &mut self,
        step: oneshot::Receiver<Step>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let step = step
                .await
                .unwrap_or_else(|_| Step::broken(strings::OPENING_BROKE));
            let _ = this.update_in(cx, |this, window, cx| this.show(step, window, cx));
        })
        .detach();
    }

    fn show(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.shown = Shown::now();
        let note = step.note;
        self.note = note.clone().map(Into::into);
        match step.found {
            Found::Open(mut data) => {
                // This view goes, so the open window shows it.
                data.note = note;
                if let Some((saver, news)) = self.saver.take() {
                    cx.emit(Opened(Cell::new(Some((data, saver, news)))));
                }
            }
            Found::Locked { wrong } => {
                self.screen = StartScreen::Locked { wrong, busy: false };
                self.password
                    .update(cx, |field, cx| field.focus(window, cx));
            }
            Found::Stopped(OpenError::InUse { pid: Some(pid) }) => {
                self.look_for_the_copy(pid, window, cx);
            }
            found => self.ask(question::of(found, self.saver.is_some()), window, cx),
        }
    }

    fn ask(&mut self, question: Option<Question>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(question) = question {
            self.screen = StartScreen::Question(question);
            self.refusal.focus(window, cx);
        }
    }

    /// Another copy has the folder: shows that one and ends, as before there is a window. It
    /// can take seconds until that copy has a window, so not on this thread.
    fn look_for_the_copy(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        let show_copy = self.show_copy;
        let looking = cx.background_spawn(async move { show_copy(pid) });
        cx.spawn_in(window, async move |this, cx| {
            let shown = looking.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if shown {
                    window.remove_window();
                } else {
                    this.shown = Shown::now();
                    let found = Found::Stopped(OpenError::InUse { pid: None });
                    this.ask(question::of(found, true), window, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

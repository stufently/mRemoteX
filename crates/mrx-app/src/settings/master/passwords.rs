//! The fields, and what comes back after they were sent.

#[cfg(test)]
use gpui_kit::App;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::{Context, Entity, Window};
use secrecy::{ExposeSecret as _, SecretString};

use super::{Kind, MasterDialog, Page};
use crate::readable;
use crate::saver::{MasterChange, NotChanged, NotSaved};
use crate::strings;
use crate::workspace::MasterChanged;

impl MasterDialog {
    /// The fields that this dialog shows, in their order.
    pub(super) fn fields(&self) -> Vec<(&'static str, &'static str, &Entity<InputState>)> {
        let old = ("master-old", strings::CURRENT_PASSWORD, &self.old);
        let new = ("master-new", strings::NEW_PASSWORD, &self.new);
        let again = ("master-again", strings::PASSWORD_AGAIN, &self.again);
        match self.kind {
            Kind::TurnOn => vec![new, again],
            Kind::Change => vec![old, new, again],
            Kind::TurnOff => vec![old],
        }
    }

    pub(super) fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.fields()[0].2.clone();
        first.update(cx, |field, cx| field.focus(window, cx));
    }

    /// The passwords leave the fields at once, whether they are right or not.
    pub(super) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.page, Page::Passwords) || self.is_busy(cx) {
            return;
        }
        let empty = self.fields().into_iter().map(|(.., field)| field);
        let mut empty = empty.filter(|field| field.read(cx).text().len() == 0);
        if let Some(field) = empty.next().cloned() {
            return field.update(cx, |field, cx| field.focus(window, cx));
        }
        let take =
            |field: &Entity<InputState>| SecretString::from(field.read(cx).text().to_string());
        let (old, new, again) = (take(&self.old), take(&self.new), take(&self.again));
        self.clear(window, cx);
        self.error = None;
        if new.expose_secret() != again.expose_secret() {
            self.fail(strings::PASSWORDS_DIFFER, cx);
            return self.focus_first(window, cx);
        }
        let delete = self.agreed.clone();
        let change = match self.kind {
            Kind::TurnOn => MasterChange::TurnOn { new, delete },
            Kind::Change => MasterChange::Change { old, new, delete },
            Kind::TurnOff => MasterChange::TurnOff { old },
        };
        self.workspace
            .update(cx, |workspace, cx| workspace.change_master(change, cx));
        cx.notify();
    }

    pub(super) fn changed(
        &mut self,
        changed: &MasterChanged,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &changed.result {
            Ok(()) => {
                window.push_notification(readable::notice(strings::master_changed(self.kind)), cx);
                self.close(window, cx);
            }
            Err(NotChanged::FilesLeft(extra)) => {
                self.fail(strings::FILES_HAVE_CHANGED, cx);
                self.ask(extra.clone(), window, cx);
            }
            // The line in the window has the buttons for this.
            Err(NotChanged::Store(NotSaved::Outside { .. } | NotSaved::RestartNeeded)) => {
                self.close(window, cx);
            }
            Err(reason) => {
                let mut text = strings::not_changed(reason);
                if !changed.still_open.is_empty() {
                    text = format!("{text} {}", strings::still_open(&changed.still_open));
                }
                self.fail(text, cx);
                self.focus_first(window, cx);
            }
        }
    }

    /// How many letters are in the fields, also in those that the dialog does not show.
    #[cfg(test)]
    pub fn typed(&self, cx: &App) -> usize {
        let fields = [&self.old, &self.new, &self.again];
        fields.map(|field| field.read(cx).text().len()).iter().sum()
    }

    /// As if the fields had taken letters while a change is on its way.
    #[cfg(test)]
    pub fn submit_this(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&self.old, &self.new, &self.again] {
            field.update(cx, |field, cx| field.set_value(text.to_owned(), window, cx));
        }
        self.submit(window, cx);
    }

    /// Also what "undo" remembers.
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&self.old, &self.new, &self.again] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }
}

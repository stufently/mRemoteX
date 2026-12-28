//! What a person has to know, and to agree to, before the passwords.

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::label::Label;
use gpui_kit::component::{Disableable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Window};

use super::view::{cancel, footer, texts};
use super::{Kind, MasterDialog, Page};
use crate::check_box::with_enter;
use crate::saver::{AskedFile, ExtraInfo};
use crate::strings;

impl MasterDialog {
    /// The files that go if the user agrees, and what to say about them.
    fn to_delete<'a>(&self, extra: &'a ExtraInfo) -> Vec<(&'static str, Vec<&'a AskedFile>)> {
        let mut lists: Vec<(_, Vec<_>)> = match self.kind {
            Kind::TurnOn => vec![
                (strings::READABLE_FILES, extra.readable.iter().collect()),
                (strings::OLD_VAULTS, extra.older_version.iter().collect()),
            ],
            // Every one of them in one of the lists: the change needs an answer about all.
            Kind::Change => {
                let copies = &extra.older_version;
                let is_copy = |file: &&AskedFile| copies.iter().any(|it| it.shown == file.shown);
                let all = extra.older_password.iter();
                let (copies, others) = all.partition(is_copy);
                vec![
                    (strings::OLDER_PASSWORD_FILES, others),
                    (strings::OLD_VAULTS, copies),
                ]
            }
            Kind::TurnOff => Vec::new(),
        };
        lists.retain(|(_, files)| !files.is_empty());
        lists
    }

    /// Without the check box nothing is turned on. Nobody can agree to delete a file that cannot be
    /// read.
    fn may_go_on(&self, extra: &ExtraInfo) -> bool {
        let lists = self.to_delete(extra).into_iter();
        let mut files = lists.flat_map(|(_, files)| files);
        (self.understood || self.kind != Kind::TurnOn) && files.all(|file| file.shown.is_readable())
    }

    pub(super) fn question(&self, extra: &ExtraInfo, cx: &Context<Self>) -> Div {
        let turning_on = self.kind == Kind::TurnOn;
        let delete = self.to_delete(extra);
        let loss = turning_on.then_some([strings::LOSS_WARNING, strings::OLD_COPIES_STAY]);
        let encrypted = (turning_on && !extra.encrypted.is_empty()).then(|| {
            (
                strings::ENCRYPTED_BY_WINDOWS,
                extra.encrypted.iter().map(strings::file_line).collect(),
                None,
            )
        });
        let nothing_to_delete = delete.is_empty();
        let last = delete.len().saturating_sub(1);
        let deleted = delete.into_iter().enumerate().map(|(list, (text, files))| {
            // Once, after all of them.
            let advice = (list == last).then_some(strings::MOVE_THEM_FIRST);
            let files: Vec<_> = files.into_iter().map(strings::asked_line).collect();
            (text, files, advice)
        });
        let lists = deleted.chain(encrypted).enumerate();
        v_flex()
            .gap_3()
            .children(loss.map(|loss| texts("loss", loss)))
            .children(lists.map(|(list, (text, files, advice))| {
                let files = files.into_iter().enumerate().map(move |(index, file)| {
                    Label::new(file).id(("extra-file", list * 1000 + index))
                });
                v_flex()
                    .gap_1()
                    .child(Label::new(text).id(("extra-text", list)))
                    .child(v_flex().pl_4().children(files))
                    .children(advice.map(|advice| Label::new(advice).id("move-first")))
            }))
            .children(turning_on.then(|| {
                with_enter(
                    Checkbox::new("understood")
                        .label(strings::I_UNDERSTAND)
                        .checked(self.understood)
                        .on_click(cx.listener(|this, checked, _, cx| {
                            this.understood = *checked;
                            cx.notify();
                        })),
                    cx.listener(|this, _, window, cx| this.go_on(window, cx)),
                )
            }))
            .child(
                footer().child(cancel(&self.refusal, false, cx)).child(
                    Button::new("master-go-on")
                        .label(match nothing_to_delete {
                            true => strings::GO_ON,
                            false => strings::DELETE_AND_GO_ON,
                        })
                        .disabled(!self.may_go_on(extra))
                        .on_click(cx.listener(|this, _, window, cx| this.go_on(window, cx))),
                ),
            )
    }

    /// The user has read the question. Nothing is deleted before the password is there.
    pub(super) fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Page::Question(extra) = &self.page else {
            return;
        };
        if self.shown.is_too_fresh() || !self.may_go_on(extra) {
            return;
        }
        // Exactly the files on the screen.
        let lists = self.to_delete(extra).into_iter();
        let agreed = lists.flat_map(|(_, files)| files);
        self.agreed = agreed.map(|file| file.shown.clone()).collect();
        self.error = None;
        self.ask_for_passwords(window, cx);
    }
}

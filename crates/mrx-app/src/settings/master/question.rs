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
use crate::saver::{ExtraInfo, FileInfo};
use crate::strings;

impl MasterDialog {
    /// The files that go if the user agrees.
    fn to_delete<'a>(&self, extra: &'a ExtraInfo) -> &'a [FileInfo] {
        match self.kind {
            Kind::TurnOn => &extra.readable,
            Kind::Change => &extra.older_password,
            Kind::TurnOff => &[],
        }
    }

    /// Without the check box nothing is turned on.
    fn may_go_on(&self) -> bool {
        self.understood || self.kind != Kind::TurnOn
    }

    pub(super) fn question(&self, extra: &ExtraInfo, cx: &Context<Self>) -> Div {
        let turning_on = self.kind == Kind::TurnOn;
        let delete = self.to_delete(extra);
        let loss = turning_on.then_some([strings::LOSS_WARNING, strings::OLD_COPIES_STAY]);
        let encrypted = (turning_on && !extra.encrypted.is_empty())
            .then(|| (strings::ENCRYPTED_BY_WINDOWS, &extra.encrypted[..], None));
        let delete_text = match self.kind {
            Kind::TurnOn => strings::READABLE_FILES,
            Kind::Change | Kind::TurnOff => strings::OLDER_PASSWORD_FILES,
        };
        let deleted =
            (!delete.is_empty()).then_some((delete_text, delete, Some(strings::MOVE_THEM_FIRST)));
        let lists = deleted.into_iter().chain(encrypted).enumerate();
        v_flex()
            .gap_3()
            .children(loss.map(|loss| texts("loss", loss)))
            .children(lists.map(|(list, (text, files, advice))| {
                let files = files.iter().enumerate().map(move |(index, file)| {
                    Label::new(strings::file_line(file)).id(("extra-file", list * 1000 + index))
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
                        .label(match delete.is_empty() {
                            true => strings::GO_ON,
                            false => strings::DELETE_AND_GO_ON,
                        })
                        .disabled(!self.may_go_on())
                        .on_click(cx.listener(|this, _, window, cx| this.go_on(window, cx))),
                ),
            )
    }

    /// The user has read the question. Nothing is deleted before the password is there.
    pub(super) fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Page::Question(extra) = &self.page else {
            return;
        };
        if self.shown.is_too_fresh() || !self.may_go_on() {
            return;
        }
        // Exactly the names on the screen.
        let agreed = self.to_delete(extra).iter();
        self.agreed = agreed.map(|file| file.name.clone()).collect();
        self.error = None;
        self.ask_for_passwords(window, cx);
    }
}

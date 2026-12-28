//! What the file has, and the two choices.

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div};

use super::ImportWindow;
use super::report::is_all_known;
use super::state::{Busy, Preview};
use crate::check_box::with_enter;
use crate::strings;

impl ImportWindow {
    pub(super) fn preview_content(&self, preview: &Preview, cx: &Context<Self>) -> Div {
        let contents = preview.contents.as_ref();
        let is_empty = contents.is_some_and(|contents| contents.import.nodes.is_empty());
        let note = if is_empty {
            Some(strings::NOTHING_IN_FILE)
        } else {
            let plan = preview.plan.as_ref();
            plan.filter(|plan| is_all_known(plan))
                .map(|_| strings::EVERYTHING_IS_HERE)
        };
        let is_shown = !self.report.is_empty() && !(is_empty && has_no_notes(preview));
        // While they are read the list is with the thread.
        let has_passwords = preview.vault.is_some()
            && contents.is_none_or(|contents| !contents.passwords.is_empty());
        v_flex()
            .gap_3()
            .children(note.map(|note| Label::new(note).id("import-note")))
            .children(is_shown.then(|| self.report.render(cx)))
            .children(has_passwords.then(|| self.passwords(cx)))
            .children(self.command_choice(preview, cx))
    }

    /// The box is only for commands that would come: a known server keeps what it has.
    fn command_choice(&self, preview: &Preview, cx: &Context<Self>) -> Option<Div> {
        let plan = preview.plan.as_ref();
        let has_new = plan.is_none_or(|plan| plan.commands > 0) && !self.commands.is_empty();
        let has_known = plan.is_some_and(|plan| plan.known_commands > 0);
        (has_new || has_known).then(|| {
            v_flex()
                .gap_2()
                .children(has_new.then(|| self.command_box(cx)))
                .children(has_known.then(|| {
                    Label::new(strings::KNOWN_COMMANDS_STAY)
                        .id("import-commands-stay")
                        .text_color(cx.theme().muted_foreground)
                }))
        })
    }

    fn passwords(&self, cx: &Context<Self>) -> Div {
        let is_fixed = matches!(self.busy, Some(Busy::Stopping | Busy::Saving));
        let check_box = Checkbox::new("import-passwords")
            .label(strings::IMPORT_PASSWORDS)
            .checked(self.with_passwords)
            .disabled(is_fixed)
            .on_click(cx.listener(|this, checked: &bool, window, cx| {
                this.want_passwords(*checked, window, cx);
            }));
        let field = self.needs_password().then(|| {
            v_flex()
                .pl_6()
                .gap_2()
                .child(Label::new(strings::MREMOTENG_PASSWORD_TEXT).id("import-password-text"))
                .child(self.password_field(cx))
        });
        v_flex()
            .gap_2()
            .child(with_enter(
                check_box,
                cx.listener(|this, _, window, cx| this.import(window, cx)),
            ))
            .children(field)
    }

    fn command_box(&self, cx: &Context<Self>) -> Div {
        let check_box = Checkbox::new("import-commands")
            .label(strings::IMPORT_COMMANDS)
            .checked(self.with_commands)
            .disabled(self.busy == Some(Busy::Saving))
            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                this.want_commands(*checked, cx);
            }));
        v_flex()
            .gap_2()
            .child(with_enter(
                check_box,
                cx.listener(|this, _, window, cx| this.import(window, cx)),
            ))
            .child(self.commands.render(cx))
    }

    pub(super) fn password_field(&self, cx: &Context<Self>) -> Div {
        let is_busy = self.busy.is_some();
        v_flex()
            .gap_1()
            .child(
                Label::new(strings::MREMOTENG_PASSWORD)
                    .id("import-password-label")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Input::new(&self.password)
                            .id("import-password")
                            .aria_label(strings::MREMOTENG_PASSWORD)
                            .disabled(is_busy),
                    )
                    .child(
                        Button::new("import-unlock")
                            .label(strings::UNLOCK)
                            .disabled(is_busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.try_password(window, cx);
                            })),
                    ),
            )
            .children(self.password_problem.map(|problem| {
                Label::new(problem)
                    .id("import-password-problem")
                    .text_xs()
                    .text_color(cx.theme().danger)
            }))
    }
}

fn has_no_notes(preview: &Preview) -> bool {
    let contents = preview.contents.as_ref();
    contents.is_none_or(|contents| contents.notes.is_empty())
}

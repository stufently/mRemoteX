//! How the window looks.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, Window};

use super::ImportWindow;
use super::state::{Busy, Step};
use crate::strings;

impl Render for ImportWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let content = match &self.step {
            Step::NoFile => v_flex().children(self.busy.is_none().then(|| self.hint(cx))),
            Step::Broken(why) => v_flex().child(
                Label::new(why.clone())
                    .id("import-broken")
                    .text_color(danger),
            ),
            Step::Locked(_) => v_flex()
                .gap_2()
                .child(Label::new(strings::FILE_IS_ENCRYPTED).id("import-locked"))
                .child(self.password_field(cx)),
            Step::Preview(preview) => self.preview_content(preview, cx),
            Step::Done(keys) => v_flex()
                .gap_3()
                .child(self.report.render(cx))
                .children(keys.as_ref().map(|keys| self.keys(keys, cx))),
        };
        let problem = self.problem.clone();
        v_flex()
            .w_full()
            .gap_3()
            .text_sm()
            .child(self.file_field(cx))
            .child(content)
            .children(self.busy.map(|busy| self.progress(busy, cx)))
            .children(
                problem.map(|problem| Label::new(problem).id("import-problem").text_color(danger)),
            )
            .child(self.buttons(cx))
    }
}

impl ImportWindow {
    fn file_field(&self, cx: &Context<Self>) -> Div {
        let is_fixed = !self.can_choose();
        v_flex()
            .gap_1()
            .child(
                Label::new(strings::IMPORT_FILE)
                    .id("import-file-label")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Input::new(&self.path)
                            .id("import-file")
                            .aria_label(strings::IMPORT_FILE)
                            .disabled(is_fixed),
                    )
                    .child(
                        Button::new("import-browse")
                            .label(strings::BROWSE)
                            .disabled(is_fixed)
                            .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))),
                    ),
            )
    }

    fn hint(&self, cx: &Context<Self>) -> Label {
        let text = match self.path.read(cx).text().len() {
            0 => strings::choose_import_file(self.source),
            _ => strings::PRESS_ENTER_TO_READ,
        };
        Label::new(text)
            .id("import-hint")
            .text_color(cx.theme().muted_foreground)
    }

    fn progress(&self, busy: Busy, cx: &Context<Self>) -> Div {
        let text: SharedString = match busy {
            Busy::File => strings::READING_FILE.into(),
            Busy::Key => strings::CHECKING_PASSWORD.into(),
            Busy::Passwords(done, all) => strings::reading_passwords(done, all).into(),
            Busy::Stopping => strings::STOPPING.into(),
            Busy::Saving => strings::IMPORTING.into(),
        };
        let stop = matches!(busy, Busy::Passwords(..)).then(|| {
            Button::new("import-stop")
                .label(strings::STOP)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.want_passwords(false, window, cx);
                }))
        });
        h_flex()
            .gap_2()
            .child(Label::new(text).id("import-progress"))
            .children(stop)
    }

    fn buttons(&self, cx: &Context<Self>) -> Div {
        let is_done = matches!(self.step, Step::Done(_));
        let close = Button::new("import-close")
            .label(if is_done {
                strings::CLOSE
            } else {
                strings::CANCEL
            })
            .disabled(self.busy == Some(Busy::Saving))
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
        let import = (!is_done).then(|| {
            Button::new("import-submit")
                .primary()
                .label(strings::IMPORT)
                .disabled(!self.can_import(cx))
                .on_click(cx.listener(|this, _, window, cx| this.import(window, cx)))
        });
        h_flex().justify_end().gap_2().child(close).children(import)
    }
}

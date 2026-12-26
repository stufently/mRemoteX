//! Lines about changes that are not saved and about files of the data folder.

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Hsla, SharedString};
use mrx_store::{DataFile, Warning};

use super::super::MainWindow;
use super::super::closing::Closing;
use crate::saver::NotSaved;
use crate::workspace::{Trouble, Workspace};
use crate::{settings, strings};

impl MainWindow {
    pub(super) fn saving(&self, cx: &Context<Self>) -> Vec<Line> {
        let Some(workspace) = self.stage.workspace().map(|workspace| workspace.read(cx)) else {
            return Vec::new();
        };
        let theme = cx.theme();
        // Yellow letters on white are hard to read.
        let (danger, warning, foreground) = (theme.danger, theme.warning, theme.foreground);
        let mut lines = Vec::new();
        if matches!(self.closing, Closing::Waiting { .. }) {
            lines.push(line(
                strings::SAVING_BEFORE_CLOSE.into(),
                foreground,
                warning,
                Vec::new(),
            ));
        }
        for trouble in workspace.troubles() {
            let buttons = ways_on(trouble, workspace, cx);
            lines.push(line(trouble.text.clone(), danger, danger, buttons));
        }
        if let Some(note) = &workspace.note {
            let close =
                button("note-read", strings::CLOSE).on_click(cx.listener(|main, _, _, cx| {
                    main.workspace(cx, |workspace, cx| {
                        workspace.note = None;
                        cx.notify();
                    });
                }));
            lines.push(line(note.clone(), foreground, warning, vec![close]));
        }
        let warnings = strings::warnings(&workspace.warnings, &workspace.document.tree);
        for (index, (text, about)) in warnings.into_iter().enumerate() {
            let about: Vec<Warning> = about.into_iter().cloned().collect();
            let mut buttons = Vec::new();
            if about.contains(&Warning::SecretsUnreadable) {
                buttons.push(
                    button("new-secrets", strings::NEW_SECRETS).on_click(cx.listener(
                        |main, _, _, cx| {
                            main.workspace(cx, |workspace, cx| workspace.start_new_secrets(cx));
                        },
                    )),
                );
            }
            buttons.push(
                Button::new(("warning-read", index))
                    .small()
                    .label(strings::CLOSE)
                    .on_click(cx.listener(move |main, _, _, cx| {
                        main.workspace(cx, |workspace, cx| workspace.dismiss(&about, cx));
                    })),
            );
            lines.push(line(text.into(), foreground, warning, buttons));
        }
        if let Some(problem) = settings::problem(cx) {
            let read = button("settings-read", strings::CLOSE)
                .on_click(|_, _, cx| settings::dismiss_problem(cx));
            lines.push(line(problem, foreground, warning, vec![read]));
        }
        lines
    }

    fn workspace(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Workspace, &mut Context<Workspace>),
    ) {
        if let Some(workspace) = self.stage.workspace().cloned() {
            workspace.update(cx, change);
        }
    }
}

/// What can be done about it. A removed key of a server must not come back, so there is no
/// "Keep mine" for the list of keys.
fn ways_on(trouble: &Trouble, workspace: &Workspace, cx: &Context<MainWindow>) -> Vec<Button> {
    // The line comes by itself, perhaps under a pointer that was about to click.
    let shown = trouble.shown;
    let restart = || {
        button("restart", strings::RESTART).on_click(cx.listener(move |main, _, window, cx| {
            if !shown.is_too_fresh() {
                main.restart(window, cx);
            }
        }))
    };
    match &trouble.reason {
        NotSaved::Outside {
            file: DataFile::KnownHosts,
            ..
        }
        | NotSaved::RestartNeeded => vec![restart()],
        NotSaved::Outside { file, .. } => {
            let file = *file;
            let keep = button("keep-mine", strings::KEEP_MINE).on_click(cx.listener(
                move |main, _, _, cx| {
                    if !shown.is_too_fresh() {
                        main.workspace(cx, |workspace, cx| workspace.keep_mine(file, cx));
                    }
                },
            ));
            vec![restart(), keep]
        }
        NotSaved::SecretsUnreadable | NotSaved::Failed(_) => {
            // Of a new key only the tab can be tried again.
            let again =
                button("save-again", strings::TRY_AGAIN).on_click(cx.listener(|main, _, _, cx| {
                    main.workspace(cx, |workspace, cx| {
                        if !workspace.is_saving() {
                            workspace.save(cx);
                        }
                    });
                }));
            workspace.unsaved().map(|_| again).into_iter().collect()
        }
    }
}

fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).small().label(label)
}

fn line(text: SharedString, color: Hsla, frame: Hsla, buttons: Vec<Button>) -> Line {
    Line {
        text,
        color,
        frame,
        buttons,
    }
}

/// A message in a frame, with what can be done about it.
pub(super) struct Line {
    pub(super) text: SharedString,
    pub(super) color: Hsla,
    pub(super) frame: Hsla,
    pub(super) buttons: Vec<Button>,
}

impl Line {
    /// The place among the lines is the id.
    pub(super) fn show(self, index: usize) -> AnyElement {
        // More than one line can have a button "Restart".
        h_flex()
            .id(("line-frame", index))
            .w_full()
            .gap_2()
            .p_2()
            .border_1()
            .border_color(self.frame)
            .rounded_md()
            .text_sm()
            .child(
                Label::new(self.text)
                    .id(("line", index))
                    .flex_1()
                    .min_w_0()
                    .text_color(self.color),
            )
            .children(self.buttons)
            .into_any_element()
    }
}

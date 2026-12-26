//! Closing the window: the last changes are saved first, or the user agrees to lose them.

use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogFooter, DialogId};
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Task, Window, px};

use super::MainWindow;
use crate::double_click::Shown;
use crate::readable;
use crate::strings;
use crate::workspace::MasterChanged;

/// How long a window that is to close waits for the disk before it asks.
pub(super) const CLOSE_LIMIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) enum Closing {
    #[default]
    No,
    /// The window goes as soon as everything is saved. The task ends the wait.
    Waiting {
        _limit: Task<()>,
    },
    Asking(DialogId),
}

impl MainWindow {
    /// The user wants to close the window. `false`: not yet.
    pub(super) fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(workspace) = self.stage.workspace().cloned() else {
            return true;
        };
        let properties = self.stage.properties();
        if properties.is_some_and(|properties| properties.read(cx).is_busy()) {
            tell_to_answer(window, cx);
            return false;
        }
        if self.finish_typing(Self::try_to_close, window, cx) {
            return false;
        }
        if workspace.read(cx).is_saved() {
            self.clear_password(cx);
            return true;
        }
        if matches!(self.closing, Closing::No) {
            workspace.update(cx, |workspace, cx| {
                workspace.has_failed = false;
                if !workspace.is_saving() {
                    workspace.save(cx);
                }
            });
            let limit = cx.spawn_in(window, async move |main, cx| {
                cx.background_executor().timer(CLOSE_LIMIT).await;
                let _ = main.update_in(cx, |main, window, cx| main.ask_to_close(window, cx));
            });
            self.closing = Closing::Waiting { _limit: limit };
            cx.notify();
        } else if matches!(self.closing, Closing::Asking(_)) {
            tell_to_answer(window, cx);
        }
        false
    }

    pub(super) fn try_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }

    /// The program ends without a chance to ask. `SaverEnd` waits for this.
    pub(super) fn save_a_last_time(&self, cx: &mut Context<Self>) {
        if let Some(workspace) = self.stage.workspace() {
            workspace.update(cx, |workspace, cx| {
                if workspace.unsaved().is_some() {
                    workspace.save(cx);
                }
            });
        }
    }

    pub(super) fn saves_have_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.stage.workspace().map(|workspace| workspace.read(cx)) else {
            return;
        };
        let (saved, saving) = (workspace.is_saved(), workspace.is_saving());
        let failed = workspace.has_failed;
        match self.closing {
            Closing::No => {}
            // The window has just learned about it, and so must the user.
            _ if saved && failed => self.stay_open(window, cx),
            // The user can have typed something meanwhile.
            _ if saved => {
                self.stay_open(window, cx);
                self.try_to_close(window, cx);
            }
            Closing::Waiting { .. } if !saving => self.ask_to_close(window, cx),
            Closing::Waiting { .. } | Closing::Asking(_) => {}
        }
    }

    fn ask_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.stage.workspace().map(|workspace| workspace.read(cx)) else {
            return;
        };
        let reason = match workspace.is_saving() {
            true if workspace.is_changing_master() => strings::MASTER_NOT_CHANGED_YET.into(),
            true => strings::NOT_SAVED_YET.into(),
            false => workspace.unsaved().cloned().unwrap_or_default(),
        };
        self.closing = Closing::Asking(open_dialog(reason, window, cx));
        cx.notify();
    }

    /// Somebody who has closed the window must learn that the password is still the old one, or
    /// that a file can be read without it.
    pub(super) fn master_has_changed(
        &mut self,
        changed: &MasterChanged,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if changed.result.is_err() || changed.warnings {
            self.stay_open(window, cx);
        }
    }

    fn stay_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Closing::Asking(dialog) = std::mem::take(&mut self.closing) {
            window.close_dialog_by_id(dialog, cx);
        }
        cx.notify();
    }

    fn close_without_saving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(workspace) = self.stage.workspace() {
            workspace.read(cx).abandon();
        }
        self.leave(window, cx);
    }

    /// Ends the program and starts it again: it reads the files as they are now.
    pub(super) fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(workspace) = self.stage.workspace() {
            workspace.read(cx).restart();
        }
        self.leave(window, cx);
    }
}

/// Every click on X replaces the last message.
fn tell_to_answer(window: &mut Window, cx: &mut Context<MainWindow>) {
    let notice = readable::info(strings::ANSWER_FIRST).id::<Closing>();
    window.push_notification(notice, cx);
}

/// The dialog gives the focus to its first control: the one that loses nothing.
fn open_dialog(
    reason: SharedString,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> DialogId {
    let main = cx.weak_entity();
    let shown = Shown::now();
    window.open_alert_dialog(cx, move |alert, _, cx| {
        let (closed, stay, close) = (main.clone(), main.clone(), main.clone());
        alert
            .width(px(480.))
            .title(strings::CLOSE_QUESTION)
            .description(readable::description(reason.clone(), cx))
            .on_close(move |_, window, cx| {
                let _ = closed.update(cx, |main, cx| main.stay_open(window, cx));
            })
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("stay-open")
                            .primary()
                            .label(strings::CANCEL)
                            .on_click(move |_, window, cx| {
                                let _ = stay.update(cx, |main, cx| main.stay_open(window, cx));
                            }),
                    )
                    .child(
                        Button::new("close-anyway")
                            .label(strings::CLOSE_WITHOUT_SAVING)
                            .on_click(move |_, window, cx| {
                                if !shown.is_too_fresh() {
                                    let _ = close.update(cx, |main, cx| {
                                        main.close_without_saving(window, cx);
                                    });
                                }
                            }),
                    ),
            )
    })
}

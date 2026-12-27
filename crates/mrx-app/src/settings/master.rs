//! The dialogs of the master password: a question about what will happen, then the passwords.
//! Nothing here keeps a password: `submit` takes them out of the fields, and closing clears
//! what is left.

mod passwords;
mod question;
mod view;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, SharedString, Subscription, Window, px};
use mrx_store::ShownFile;

use crate::double_click::Shown;
use crate::saver::ExtraInfo;
use crate::strings;
use crate::workspace::Workspace;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    TurnOn,
    Change,
    TurnOff,
}

enum Page {
    /// The thread of the saver looks for files that need a question.
    Looking,
    Question(ExtraInfo),
    Passwords,
}

pub struct MasterDialog {
    workspace: Entity<Workspace>,
    kind: Kind,
    page: Page,
    /// The box "I understand".
    understood: bool,
    /// The files that were on the screen when the user agreed to delete them, as they were then.
    agreed: Vec<ShownFile>,
    /// Why the last try has not worked.
    error: Option<SharedString>,
    old: Entity<InputState>,
    new: Entity<InputState>,
    again: Entity<InputState>,
    /// The button that changes nothing. It has the keyboard when a question comes.
    refusal: FocusHandle,
    shown: Shown,
    dialog: Option<DialogId>,
    _events: [Subscription; 4],
}

pub fn open(
    kind: Kind,
    workspace: Entity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MasterDialog> {
    let view = cx.new(|cx| MasterDialog::new(kind, workspace, window, cx));
    let shown = view.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, cx| {
        let busy = shown.read(cx).is_busy(cx);
        let closed = shown.clone();
        dialog
            .title(strings::master_title(kind))
            .w(px(520.))
            // The passwords must not go with a click next to the dialog.
            .overlay_closable(false)
            .keyboard(!busy)
            .close_button(!busy)
            // Enter in a field also asks the dialog to close.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                closed.update(cx, |this, cx| this.clear(window, cx));
            })
            .child(shown.clone())
    });
    view.update(cx, |this, cx| {
        this.dialog = Some(dialog);
        this.begin(window, cx);
    });
    view
}

impl MasterDialog {
    fn new(
        kind: Kind,
        workspace: Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let [old, new, again] =
            [(); 3].map(|()| cx.new(|cx| InputState::new(window, cx).masked(true)));
        let enter = |field: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>| {
            cx.subscribe_in(field, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.submit(window, cx);
                }
            })
        };
        let events = [
            enter(&old, window, cx),
            enter(&new, window, cx),
            enter(&again, window, cx),
            cx.subscribe_in(&workspace, window, |this, _, changed, window, cx| {
                this.changed(changed, window, cx);
            }),
        ];
        Self {
            workspace,
            kind,
            page: Page::Looking,
            understood: false,
            agreed: Vec::new(),
            error: None,
            old,
            new,
            again,
            refusal: cx.focus_handle(),
            shown: Shown::now(),
            dialog: None,
            _events: events,
        }
    }

    pub fn is_busy(&self, cx: &App) -> bool {
        self.workspace.read(cx).is_changing_master()
    }

    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refusal.focus(window, cx);
        if self.kind == Kind::TurnOff {
            return self.ask_for_passwords(window, cx);
        }
        let extra = self.workspace.read(cx).extra_files();
        cx.spawn_in(window, async move |this, cx| {
            let extra = extra.await;
            let _ = this.update_in(cx, |this, window, cx| match extra {
                Ok(Ok(extra)) => this.ask(extra, window, cx),
                Ok(Err(error)) => this.fail(strings::extra_files_unknown(&error), cx),
                Err(_) => this.fail(strings::extra_files_unknown(strings::SAVING_BROKE), cx),
            });
        })
        .detach();
    }

    /// Turning on always has something to say. A change only has a question about files.
    fn ask(&mut self, extra: ExtraInfo, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind == Kind::Change && extra.older_password.is_empty() {
            return self.ask_for_passwords(window, cx);
        }
        self.page = Page::Question(extra);
        self.shown = Shown::now();
        self.refusal.focus(window, cx);
        cx.notify();
    }

    fn ask_for_passwords(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Passwords;
        self.focus_first(window, cx);
        cx.notify();
    }

    fn fail(&mut self, error: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }
}

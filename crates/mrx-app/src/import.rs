//! The window that brings the connections of another program into the tree: first it shows what
//! would come, then all of it comes with one save. The file is only read.

mod apply;
mod computer;
mod file;
mod keys;
mod lines;
mod password;
mod passwords;
mod preview;
mod progress;
mod reading;
mod report;
mod saving;
mod state;
mod view;
mod work;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Subscription, Window, px};
use mrx_core::OriginSource;

use crate::changes::QuestionGuard;
use crate::double_click::Shown;
use crate::strings;
use crate::workspace::Workspace;
#[cfg(test)]
pub use computer::Computer;
#[cfg(not(test))]
use computer::Computer;
use lines::Lines;
pub use reading::ReadError;
use saving::Saving;
use state::{Busy, Step};
use work::Work;

pub struct ImportWindow {
    source: OriginSource,
    workspace: Entity<Workspace>,
    computer: Computer,
    path: Entity<InputState>,
    /// The text of the field that `step` is about.
    read_path: String,
    password: Entity<InputState>,
    password_problem: Option<&'static str>,
    step: Step,
    busy: Option<Busy>,
    work: Option<Work>,
    saving: Option<Saving>,
    with_passwords: bool,
    with_commands: bool,
    /// Why the last try has not worked.
    problem: Option<SharedString>,
    report: Lines,
    commands: Lines,
    /// When the numbers came.
    shown: Shown,
    /// The program does not close over what was begun here.
    guard: Option<QuestionGuard>,
    dialog: Option<DialogId>,
    _events: [Subscription; 3],
}

/// Shows the window, or the one that is open.
pub fn open(source: OriginSource, workspace: Entity<Workspace>, window: &mut Window, cx: &mut App) {
    if let Some(open) = workspace.read(cx).import.upgrade()
        && open.read(cx).dialog.is_some()
    {
        return open.update(cx, |this, cx| this.focus_path(window, cx));
    }
    let view = cx.new(|cx| ImportWindow::new(source, workspace.clone(), window, cx));
    workspace.update(cx, |workspace, _| workspace.import = view.downgrade());
    let shown = view.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, cx| {
        let is_saving = shown.read(cx).busy == Some(Busy::Saving);
        let closed = shown.clone();
        dialog
            .title(strings::import_title(source))
            .w(px(580.))
            // A click next to the window must not lose what was begun.
            .overlay_closable(false)
            .keyboard(!is_saving)
            .close_button(!is_saving)
            // Enter in a field also asks the dialog to close.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                closed.update(cx, |this, cx| this.clear(window, cx));
            })
            .child(shown.clone())
    });
    view.update(cx, |this, cx| {
        this.dialog = Some(dialog);
        this.focus_path(window, cx);
        this.look_for_usual_file(window, cx);
    });
}

impl ImportWindow {
    fn new(
        source: OriginSource,
        workspace: Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path = cx.new(|cx| InputState::new(window, cx));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let events = [
            cx.subscribe_in(&path, window, Self::path_event),
            cx.subscribe_in(&password, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.try_password(window, cx);
                }
            }),
            cx.observe_in(&workspace, window, |this, _, _, cx| {
                this.follow_save(cx);
                this.follow_keys(cx);
            }),
        ];
        Self {
            source,
            guard: Some(workspace.read(cx).questions.hold()),
            workspace,
            computer: Computer::of(cx),
            path,
            read_path: String::new(),
            password,
            password_problem: None,
            step: Step::NoFile,
            busy: None,
            work: None,
            saving: None,
            with_passwords: false,
            with_commands: false,
            problem: None,
            report: Lines::new("import-report", strings::IMPORT_REPORT, cx),
            commands: Lines::new("import-command-list", strings::COMMANDS_IN_FILE, cx),
            shown: Shown::now(),
            dialog: None,
            _events: events,
        }
    }

    fn focus_path(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.path.update(cx, |path, cx| path.focus(window, cx));
    }

    /// Ends all work and forgets the file and its passwords.
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = None;
        self.guard = None;
        self.forget_file(window, cx);
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A button that looks disabled can still have the keyboard.
        if self.busy == Some(Busy::Saving) {
            return;
        }
        if let Some(dialog) = self.dialog.take() {
            self.clear(window, cx);
            window.close_dialog_by_id(dialog, cx);
        }
    }

    #[cfg(test)]
    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    /// Something is left that opens the passwords of the file.
    #[cfg(test)]
    pub fn knows_key(&self) -> bool {
        let Step::Preview(preview) = &self.step else {
            return false;
        };
        let vault = preview.vault.as_ref();
        vault.is_some_and(|vault| vault.key.is_some())
    }

    /// How many letters of a password are in the field.
    #[cfg(test)]
    pub fn typed(&self, cx: &App) -> usize {
        self.password.read(cx).text().len()
    }
}

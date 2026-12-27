//! Choosing a file and reading it.

use std::path::PathBuf;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{Context, Entity, Focusable as _, PathPromptOptions, Window};
use mrx_import::Contents;

use super::ImportWindow;
use super::reading::{Loaded, ReadError, Vault, on_thread, read};
use super::state::{Busy, Preview, Step};
use crate::double_click::Shown;
use crate::strings;

impl ImportWindow {
    pub(super) fn path_event(
        &mut self,
        path: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_other = *path.read(cx).text() != self.read_path;
        match event {
            // From here on nothing of the former file counts.
            InputEvent::Change if is_other => self.forget_file(window, cx),
            InputEvent::PressEnter { .. } => self.read_typed(window, cx),
            // The field keeps the focus when the user goes to another program.
            InputEvent::Blur if is_other && !path.focus_handle(cx).is_focused(window) => {
                self.read_typed(window, cx);
            }
            InputEvent::Change | InputEvent::Blur | InputEvent::Focus => {}
        }
    }

    pub(super) fn can_choose(&self) -> bool {
        self.dialog.is_some() && self.busy != Some(Busy::Saving) && !matches!(self.step, Step::Done)
    }

    fn read_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_choose() {
            return;
        }
        let typed = self.path.read(cx).text().to_string();
        // Windows copies a path with quotes.
        let path = typed.trim().trim_matches('"').to_owned();
        self.forget_file(window, cx);
        if !path.is_empty() {
            self.read_path = typed;
            self.read(path.into(), window, cx);
        }
    }

    pub(super) fn look_for_usual_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.computer.usual_file(self.source) else {
            return;
        };
        let found = on_thread(move || path.is_file().then_some(path));
        let task = self.wait_for(
            found,
            |this, path, window, cx| {
                if let Some(path) = path.flatten() {
                    this.choose(path, window, cx);
                }
            },
            window,
            cx,
        );
        self.begin(Busy::File, task, cx);
    }

    fn choose(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_file(window, cx);
        let text = path.to_string_lossy().into_owned();
        self.read_path.clone_from(&text);
        self.path
            .update(cx, |field, cx| field.set_value(text, window, cx));
        self.read(path, window, cx);
    }

    /// The window of the system for choosing a file.
    pub(super) fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_choose() {
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update_in(cx, |this, window, cx| match chosen {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next()
                        && this.can_choose()
                    {
                        this.choose(path, window, cx);
                    }
                }
                Ok(Err(_)) => {
                    this.problem = Some(strings::NO_FILE_DIALOG.into());
                    cx.notify();
                }
                // Cancelled.
                Ok(Ok(None)) | Err(_) => {}
            });
        })
        .detach();
    }

    fn read(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let (source, computer) = (self.source, self.computer.clone());
        let loaded = on_thread(move || read(source, &path, computer));
        let task = self.wait_for(loaded, Self::loaded, window, cx);
        self.begin(Busy::File, task, cx);
    }

    fn loaded(
        &mut self,
        loaded: Option<Result<Loaded, ReadError>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match loaded {
            Some(Ok(Loaded::Locked(file))) => {
                self.step = Step::Locked(file);
                self.focus_password(window, cx);
            }
            Some(Ok(Loaded::Open(contents, vault))) => self.preview(contents, vault, cx),
            Some(Err(error)) => self.step = Step::Broken(strings::read_error(error).into()),
            None => self.step = Step::Broken(strings::IMPORT_BROKE.into()),
        }
    }

    pub(super) fn preview(
        &mut self,
        contents: Contents,
        vault: Option<Vault>,
        cx: &mut Context<Self>,
    ) {
        self.commands.set(super::report::commands(&contents));
        // Without a password in the file nothing is left to open, so the key goes at once.
        let vault = vault.filter(|_| !contents.passwords.is_empty());
        self.step = Step::Preview(Box::new(Preview {
            contents: Some(contents),
            vault,
            plan: None,
            has_passwords: false,
        }));
        self.shown = Shown::now();
        self.make_plan(cx);
    }

    /// Also what was chosen and typed for it: another file is another decision.
    pub(super) fn forget_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.work = None;
        self.busy = None;
        self.step = Step::NoFile;
        self.read_path.clear();
        self.problem = None;
        (self.with_passwords, self.with_commands) = (false, false);
        self.report.set(Vec::new());
        self.commands.set(Vec::new());
        self.clear_password(window, cx);
        cx.notify();
    }
}

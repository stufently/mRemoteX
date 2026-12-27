//! What would come into the tree, and bringing it there.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{App, Context, Window};
use mrx_core::{Command, Document, Import, ImportOptions};

use super::ImportWindow;
use super::report::report;
use super::state::{Busy, Step};
use crate::changes::{self, Outcome};
use crate::double_click::Shown;
use crate::strings;
use crate::workspace::Before;

/// For the time of the command.
struct Lent {
    import: Option<Rc<Import>>,
    before: Option<Before>,
}

impl ImportWindow {
    fn options(&self) -> ImportOptions {
        ImportOptions {
            commands: self.with_commands,
            fill_passwords: self.with_passwords,
        }
    }

    /// Compares the list with the tree of now.
    pub(super) fn make_plan(&mut self, cx: &mut Context<Self>) {
        let (source, options) = (self.source, self.options());
        let Step::Preview(preview) = &mut self.step else {
            return;
        };
        let Some(contents) = &preview.contents else {
            return;
        };
        let document = &self.workspace.read(cx).document;
        match document.plan_import(&contents.import, options) {
            Ok(plan) => {
                self.report.set(report(source, contents, &plan, false));
                preview.plan = Some(plan);
            }
            Err(error) => {
                self.report.set(Vec::new());
                preview.plan = None;
                self.problem = Some(strings::import_refused(&error).into());
            }
        }
        cx.notify();
    }

    pub(super) fn want_commands(&mut self, wanted: bool, cx: &mut Context<Self>) {
        if !matches!(self.busy, Some(Busy::Saving)) {
            self.with_commands = wanted;
            self.problem = None;
            self.make_plan(cx);
            cx.notify();
        }
    }

    pub(super) fn can_import(&self, cx: &App) -> bool {
        let Step::Preview(preview) = &self.step else {
            return false;
        };
        let is_this_file = *self.path.read(cx).text() == self.read_path;
        let plan = preview.plan.as_ref();
        self.busy.is_none()
            && is_this_file
            && preview.contents.is_some()
            && preview.has_passwords == self.with_passwords
            && plan.is_some_and(|plan| plan.changes_anything())
    }

    /// All of it with one command and one save.
    pub(super) fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_import(cx) || self.shown.is_too_fresh() {
            return;
        }
        let options = self.options();
        let Step::Preview(preview) = &mut self.step else {
            return;
        };
        let (Some(contents), Some(plan)) = (&mut preview.contents, preview.plan.clone()) else {
            return;
        };
        let import = std::mem::replace(&mut contents.import, nothing());
        let lent = Rc::new(RefCell::new(Lent {
            import: Some(Rc::new(import)),
            before: None,
        }));
        let of_command = lent.clone();
        // None if the tree is not the one of the numbers on the screen.
        let make = Rc::new(move |document: &Document| {
            let mut lent = of_command.borrow_mut();
            let import = lent.import.clone()?;
            if document.plan_import(&import, options).ok()? != plan {
                return None;
            }
            lent.before = Some(Before::of(document));
            Some(Command::Import { import, options })
        });
        self.problem = None;
        self.busy = Some(Busy::Saving);
        cx.notify();
        let this = cx.entity();
        let workspace = self.workspace.clone();
        changes::run(&workspace, make, window, cx, move |outcome, _, cx| {
            let mut lent = lent.borrow_mut();
            // The command is gone, so nobody else has it.
            let import = lent.import.take().and_then(Rc::into_inner);
            let before = lent.before.take();
            this.update(cx, |this, cx| {
                this.give_back(import);
                match (outcome, before) {
                    (Outcome::Done(_), Some(before)) => this.wait_for_save(before, cx),
                    (Outcome::Failed(error), _) => {
                        this.busy = None;
                        this.not_applied(&strings::import_refused(&error), cx);
                    }
                    _ => this.busy = None,
                }
                cx.notify();
            });
        });
    }

    fn give_back(&mut self, import: Option<Import>) {
        if let Step::Preview(preview) = &mut self.step
            && let (Some(contents), Some(import)) = (&mut preview.contents, import)
        {
            contents.import = import;
        }
    }

    /// Nothing has changed. Either the numbers are other ones now, or this error is the reason.
    pub(super) fn not_applied(&mut self, error: &str, cx: &mut Context<Self>) {
        let plan = |this: &Self| match &this.step {
            Step::Preview(preview) => preview.plan.clone(),
            _ => None,
        };
        let old = plan(self);
        self.make_plan(cx);
        let new = plan(self);
        if new.is_some() {
            let is_same = old == new;
            let problem = if is_same {
                error
            } else {
                strings::TREE_HAS_CHANGED
            };
            self.problem = Some(problem.to_owned().into());
        }
        self.shown = Shown::now();
    }
}

fn nothing() -> Import {
    Import {
        nodes: Vec::new(),
        skip_empty_folders: false,
    }
}

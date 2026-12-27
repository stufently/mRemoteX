//! The save after an import: without it the tree goes back to what it was.

use gpui_kit::Context;

use super::ImportWindow;
use super::report::report;
use super::state::Step;
use crate::strings;
use crate::workspace::Before;

/// The import is in the tree, and the disk has not answered yet.
pub(super) struct Saving {
    number: u64,
    before: Before,
}

impl ImportWindow {
    pub(super) fn wait_for_save(&mut self, before: Before, cx: &mut Context<Self>) {
        let workspace = self.workspace.read(cx);
        self.saving = Some(Saving {
            number: workspace.last_save(),
            before,
        });
        // From here on closing the program waits for the save, as after any other change.
        self.guard = None;
    }

    /// The workspace has news.
    pub(super) fn follow_save(&mut self, cx: &mut Context<Self>) {
        let number = self.saving.as_ref().map(|saving| saving.number);
        let Some(saved) = number.and_then(|it| self.workspace.read(cx).end_of_save(it)) else {
            return;
        };
        let Some(saving) = self.saving.take() else {
            return;
        };
        self.busy = None;
        let Err(reason) = saved else {
            return self.done(cx);
        };
        let is_back = self.workspace.update(cx, |workspace, cx| {
            workspace.take_back(saving.number, saving.before, cx)
        });
        if is_back {
            self.guard = Some(self.workspace.read(cx).questions.hold());
            self.not_applied(&strings::import_not_saved(&reason), cx);
        } else {
            self.problem = Some(strings::import_only_in_memory(&reason).into());
            self.done(cx);
        }
        cx.notify();
    }

    fn done(&mut self, cx: &mut Context<Self>) {
        if let Step::Preview(preview) = &self.step
            && let (Some(contents), Some(plan)) = (&preview.contents, &preview.plan)
        {
            self.report.set(report(self.source, contents, plan, true));
        }
        // The passwords go with the list.
        self.step = Step::Done;
        cx.notify();
    }
}

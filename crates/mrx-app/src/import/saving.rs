//! The save after an import: without it the tree goes back to what it was.

use gpui_kit::Context;
use mrx_core::{Before, Tree};

use super::ImportWindow;
use super::keys::Keys;
use super::report::report;
use super::state::Step;
use crate::saver::Saved;
use crate::strings;

/// The import is in the tree, but perhaps not on the disk.
pub(super) struct Saving {
    number: u64,
    /// Before and right after the import. None: it stays in any case.
    way_back: Option<(Before, Tree)>,
    /// For the page after it.
    keys: Option<Keys>,
}

impl ImportWindow {
    pub(super) fn wait_for_save(&mut self, before: Before, cx: &mut Context<Self>) {
        let workspace = self.workspace.read(cx);
        let tree = &workspace.document.tree;
        let import = match &self.step {
            Step::Preview(preview) => preview.contents.as_ref().map(|contents| &contents.import),
            _ => None,
        };
        let keys = import.and_then(|it| Keys::after_import(self.source, it, &before, tree));
        self.saving = Some(Saving {
            number: workspace.last_save(),
            way_back: Some((before, tree.clone())),
            keys,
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
        let way_back = self.saving.as_mut().and_then(|it| it.way_back.take());
        let Some((before, after)) = way_back else {
            return self.tell_end(saved, cx);
        };
        self.busy = None;
        let is_back = saved.is_err()
            && self
                .workspace
                .update(cx, |workspace, cx| workspace.take_back(before, &after, cx));
        match saved {
            Err(reason) if is_back => {
                self.saving = None;
                self.guard = Some(self.workspace.read(cx).questions.hold());
                self.not_applied(&strings::import_not_saved(&reason), cx);
                cx.notify();
            }
            saved => {
                self.done();
                self.tell_end(saved, cx);
            }
        }
    }

    /// The import stays in the tree. A later save can still bring it to the disk, or fail for
    /// another reason.
    fn tell_end(&mut self, saved: Saved, cx: &mut Context<Self>) {
        self.problem = match saved {
            Ok(()) => {
                self.saving = None;
                None
            }
            Err(reason) => Some(strings::import_only_in_memory(&reason).into()),
        };
        cx.notify();
    }

    fn done(&mut self) {
        if let Step::Preview(preview) = &self.step
            && let (Some(contents), Some(plan)) = (&preview.contents, &preview.plan)
        {
            self.report.set(report(contents, plan, true));
        }
        // The passwords go with the list.
        let keys = self.saving.as_mut().and_then(|saving| saving.keys.take());
        self.step = Step::Done(keys);
    }
}

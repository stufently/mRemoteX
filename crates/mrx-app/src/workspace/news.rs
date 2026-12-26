//! What the thread of the saver tells without having been asked.

use gpui_kit::Context;
use mrx_store::Warning;

use super::Workspace;
use super::trouble::Trouble;
use crate::saver::{News, NotSaved};

impl Workspace {
    pub(super) fn on_news(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Warnings(warnings) => self.warn(warnings),
            // The tab shows any other reason.
            News::Keys(Err(NotSaved::Failed(_))) => {}
            News::Keys(saved) => self.other = saved.err().map(Trouble::of_keys),
        }
        cx.notify();
    }

    pub(super) fn warn(&mut self, warnings: Vec<Warning>) {
        for warning in warnings {
            if !self.warnings.contains(&warning) {
                self.warnings.push(warning);
            }
        }
    }
}

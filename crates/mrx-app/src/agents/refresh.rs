//! When something looks different: after an answer, and after a pause without one.

use std::collections::HashSet;
use std::time::Instant;

use gpui_kit::Context;

use super::Agents;
use super::entry::Entry;

impl Agents {
    /// Tells only if something looks different now.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.note_losses(cx);
        let sessions = self.sessions.read(cx);
        let known: HashSet<_> = sessions.servers().collect();
        self.panes.retain(|id, _| known.contains(&id.server));
        self.clients.retain(|id, _| known.contains(id));
        let drawn = self.draw(sessions, now);
        self.wait_for_a_change(now, cx);
        if self.drawn != drawn {
            self.drawn = drawn;
            cx.notify();
        }
    }

    /// A pause can end without another report.
    fn wait_for_a_change(&mut self, now: Instant, cx: &mut Context<Self>) {
        let entries = self.panes.values().chain(self.tabs.values());
        // One in the past is over.
        let changes = entries.filter_map(Entry::next_change);
        let next = changes.filter(|then| *then > now).min();
        if next == self.timer.as_ref().map(|(then, _)| *then) {
            return;
        }
        self.timer = next.map(|then| {
            let timer = cx.background_executor().timer(then - now);
            let task = cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update(cx, |this: &mut Self, cx| {
                    this.timer = None;
                    this.refresh(cx);
                });
            });
            (then, task)
        });
    }
}

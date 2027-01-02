//! The ends that somebody has seen, as `session.json` has them.

use gpui_kit::Context;
use mrx_agent::{PaneId, Seen, Stamp};
use mrx_core::SeenEnd;

use super::Agents;
use super::entry::Entry;

pub fn read(saved: &[SeenEnd]) -> Seen {
    let mut seen = Seen::default();
    for end in saved {
        if let Some(stamp) = Stamp::new(&end.stamp) {
            let pane = PaneId {
                server: end.server,
                server_pid: end.pid,
                server_start: end.start,
                pane: end.pane,
            };
            seen.remember(pane, stamp);
        }
    }
    seen
}

impl Agents {
    /// Notes that a person sees the agent on the screen.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        let mut tabs = self.open.tabs.iter();
        let Some(tab) = tabs.find(|tab| Some(tab.id) == self.open.on_screen) else {
            return;
        };
        if let Some(entry) = self.tabs.get_mut(&tab.id) {
            entry.look();
        }
        let Some(pane) = self.pane_in(tab, self.sessions.read(cx)) else {
            return;
        };
        if let Some(end) = self.panes.get_mut(&pane).and_then(Entry::look) {
            self.seen.remember(pane, end);
            self.save_seen(cx);
        }
    }

    fn save_seen(&mut self, cx: &mut Context<Self>) {
        self.workspace.update(cx, |workspace, cx| {
            let tree = &workspace.document.tree;
            self.seen.retain_servers(|id| tree.get(id).is_some());
            let seen = self.seen.iter().map(|(pane, stamp)| SeenEnd {
                server: pane.server,
                pid: pane.server_pid,
                start: pane.server_start,
                pane: pane.pane,
                stamp: stamp.as_str().to_owned(),
            });
            workspace.set_seen(seen.collect(), cx);
        });
    }
}

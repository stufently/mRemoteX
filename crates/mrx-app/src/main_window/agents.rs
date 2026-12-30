//! What the agents in the tabs say about themselves.

use gpui_kit::{Context, Task};

use super::MainWindow;
use crate::session_tab::SessionTab;
use crate::terminal_view::REPORT_PAUSE;

/// Passes each new report to the window. A hidden terminal looks at nothing, so this does not
/// depend on its view.
pub(super) fn hear(tab: &SessionTab, cx: &Context<MainWindow>) -> Task<()> {
    let (id, terminal) = (tab.id, tab.terminal());
    cx.spawn(async move |main, cx| {
        loop {
            terminal.agent.news().await;
            let update = main.update(cx, |main, _| main.agent_reported(id));
            if update.is_err() {
                return;
            }
            cx.background_executor().timer(REPORT_PAUSE).await;
        }
    })
}

impl MainWindow {
    /// The agent of this tab has said something, perhaps the same as before, or it is gone.
    fn agent_reported(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.take_report();
        }
    }
}

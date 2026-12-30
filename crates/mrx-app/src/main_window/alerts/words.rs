//! The text of a notification.

use gpui_kit::Context;
use mrx_core::SavedTab;

use crate::agents::waiting::Place;
use crate::alerts::Alert;
use crate::main_window::MainWindow;
use crate::main_window::agents::AgentTarget;
use crate::strings;
use crate::visible::short_text;

impl MainWindow {
    /// Only names that the user has given, and no address: Windows keeps the text.
    pub(super) fn alert_text(&self, alert: &Alert, cx: &Context<Self>) -> (String, String) {
        let [about] = alert.about[..] else {
            let title = strings::agents_wait(alert.about.len());
            return (title, strings::ALERT_FOR_SEVERAL.to_owned());
        };
        let place = match about.place {
            Place::Pane(pane) => {
                let server = self.stage.workspace().and_then(|workspace| {
                    let node = workspace.read(cx).document.tree.get(pane.server)?;
                    Some(node.name.clone())
                });
                let server = server.unwrap_or_default();
                let session = self.target_of(pane, cx).and_then(|target| match target {
                    AgentTarget::Pane(server, key, _) => {
                        self.stage.sessions()?.read(cx).saved(server, &key)
                    }
                    AgentTarget::Tab(_) => None,
                });
                match session {
                    Some(session) => strings::session_at(&session.name, &server),
                    None => short_text(&server),
                }
            }
            Place::Tab(id) => {
                let origin = self.tabs.iter().find(|tab| tab.id == id);
                match origin.map(|tab| &tab.origin) {
                    Some(origin) if !matches!(origin.saved, SavedTab::Address { .. }) => {
                        short_text(&origin.name)
                    }
                    _ => strings::IN_QUICK_CONNECTION.to_owned(),
                }
            }
        };
        (strings::agent_waits(about.agent), place)
    }
}

//! The text of a notification.

use gpui_kit::Context;
use mrx_core::{NodeId, SavedTab};
use mrx_term::Message;

use crate::agents::waiting::Place;
use crate::alerts::{About, Kind};
use crate::main_window::MainWindow;
use crate::main_window::agents::AgentTarget;
use crate::strings;
use crate::visible::{cut_text, short_text};

/// Most characters of a title and of a text that come from a program.
const TITLE: usize = 60;
const TEXT: usize = 200;

fn one_line(text: &str) -> String {
    cut_text(&text.replace(char::is_whitespace, " "), TEXT)
}

impl MainWindow {
    /// The title is ours and has only names that the user has given, and no address: Windows keeps
    /// it. The text is what the agent has written, if it has: a person wants to know what it asks.
    pub(super) fn agents_text(&self, about: &[About], cx: &Context<Self>) -> (String, String) {
        if let [about] = about {
            let place = match about.place {
                Place::Pane(pane) => {
                    let server = self.name_of(pane.server, cx);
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
                    let place = self.name_of_tab(id, cx);
                    place.unwrap_or_else(|| strings::IN_QUICK_CONNECTION.to_owned())
                }
            };
            let title = match about.kind {
                Kind::Waits => strings::agent_waits(about.agent),
                Kind::Ended { has_failed } => strings::agent_has_ended(about.agent, has_failed),
            };
            let now = cx.background_executor().now();
            let agents = self.stage.agents();
            let message = agents.and_then(|agents| agents.read(cx).message_at(about.place, now));
            return match message.map(|message| one_line(&message)) {
                Some(text) if !text.trim().is_empty() => (strings::alert_at(&title, &place), text),
                _ => (title, place),
            };
        }
        let failed = Kind::Ended { has_failed: true };
        let failed = about.iter().filter(|about| about.kind == failed).count();
        let (title, text) = match about.iter().any(|about| about.kind == Kind::Waits) {
            true => (
                strings::agents_wait(about.len()),
                strings::ALERT_FOR_SEVERAL,
            ),
            false => (
                strings::agents_have_ended(about.len(), failed),
                strings::ENDS_OF_SEVERAL,
            ),
        };
        (title, text.to_owned())
    }

    /// The title is ours, so a server cannot speak for the program. Its text goes to Windows only
    /// here and above.
    pub(super) fn message_text(
        &self,
        tab: u64,
        message: &Message,
        cx: &Context<Self>,
    ) -> (String, String) {
        let place = self.name_of_tab(tab, cx);
        let text = one_line(&message.text);
        let text = match &message.title {
            Some(title) => format!("{}: {text}", cut_text(title, TITLE)),
            None => text,
        };
        (strings::message_from(place.as_deref()), text)
    }

    /// None: it has only an address.
    fn name_of_tab(&self, id: u64, cx: &Context<Self>) -> Option<String> {
        let tab = self.tabs.iter().find(|tab| tab.id == id)?;
        match &tab.origin.saved {
            SavedTab::Address { .. } => None,
            SavedTab::Tmux { server, session } => {
                let server = self.name_of(*server, cx);
                Some(strings::session_at(&session.name, &server))
            }
            SavedTab::Server(_) | SavedTab::Local(_) => Some(short_text(&tab.origin.name)),
        }
    }

    fn name_of(&self, server: NodeId, cx: &Context<Self>) -> String {
        let name = self.stage.workspace().and_then(|workspace| {
            let node = workspace.read(cx).document.tree.get(server)?;
            Some(node.name.clone())
        });
        name.unwrap_or_default()
    }
}

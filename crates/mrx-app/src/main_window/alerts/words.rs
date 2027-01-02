//! The text of a notification.

use std::iter;

use gpui_kit::Context;
use mrx_core::{NodeId, SavedTab};
use mrx_term::Message;

use crate::agents::waiting::Place;
use crate::alerts::{About, Kind, News, asked};
use crate::main_window::MainWindow;
use crate::main_window::agents::AgentTarget;
use crate::strings;
use crate::visible::{cut_text, short_text};

/// Most characters of a title and of a text that come from a program.
const TITLE: usize = 60;
const TEXT: usize = 200;
/// The same of a text from a screen.
const READ: usize = asked::CHARS;
/// The start of an answer in so many characters is no chance.
const SAME: usize = 20;

fn one_line(text: &str) -> String {
    cut_text(&text.replace(char::is_whitespace, " "), TEXT)
}

/// Keeps its lines: a command of several is hard to read in one.
fn lines(text: &str) -> String {
    let mut shown = String::new();
    for (index, line) in text.split('\n').enumerate() {
        let used = shown.chars().count();
        if index > 0 {
            if used >= READ {
                shown.push('…');
                break;
            }
            shown.push('\n');
        }
        let short = cut_text(line, READ.saturating_sub(used));
        shown.push_str(&short);
        if short.chars().count() > READ.saturating_sub(used) {
            break;
        }
    }
    shown
}

/// The words of a program. The title of the alert is ours, so a server cannot speak for this one.
fn message_text(message: &Message) -> String {
    let text = one_line(&message.text);
    match &message.title {
        Some(title) => format!("{}: {text}", cut_text(title, TITLE)),
        None => text,
    }
}

/// What the agent has said under the words of the program, if they do not have it already.
fn with_answer(words: String, text: Option<String>) -> String {
    let Some(text) = text else {
        return words;
    };
    // The program can send the marks of a list or of bold letters, which the screen does not have.
    let letters = |text: &str| {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let answer = letters(&text);
    // The name of the agent can stand before it, and the answer has colons of its own.
    let names = words.match_indices(": ").map(|(at, sign)| at + sign.len());
    let is_start = iter::once(0).chain(names).any(|at| {
        let start: String = letters(&words[at..]).chars().take(SAME).collect();
        start.chars().count() == SAME && answer.starts_with(&start)
    });
    match is_start || letters(&words).contains(&answer) {
        true => words,
        false => format!("{words}\n{}", lines(&text)),
    }
}

impl MainWindow {
    /// `text`: what the screen of the agent has said. Windows gets a text of a program or an agent
    /// only from here.
    pub(super) fn text_of_alert(
        &self,
        news: &News,
        message: Option<&Message>,
        text: Option<String>,
        cx: &Context<Self>,
    ) -> (String, String) {
        match (news, message) {
            (News::Agents(about), _) => self.agents_text(about, text, cx),
            (News::Message(speaker), message) => {
                let place = self.name_of_tab(speaker.tab, cx);
                let words = message.map(message_text).unwrap_or_default();
                (
                    strings::message_from(place.as_deref()),
                    with_answer(words, text),
                )
            }
        }
    }

    /// The title is ours and has only names that the user has given, and no address: Windows keeps
    /// it. The text is what the agent says, if it does: a person wants to know what it asks.
    fn agents_text(
        &self,
        about: &[About],
        text: Option<String>,
        cx: &Context<Self>,
    ) -> (String, String) {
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
            let text = text.map(|text| lines(&text));
            let text = text.or_else(|| Some(one_line(&self.own_text(about, cx)?)));
            return match text {
                Some(text) => (strings::alert_at(&title, &place), text),
                None => (title, place),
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

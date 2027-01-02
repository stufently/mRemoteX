//! The agent in a tab without tmux, by its own words.

use std::sync::Arc;

use mrx_agent::Raw;
use mrx_core::{Agent, SavedTab};
use mrx_term::{Offers, Programs};

use super::SessionTab;
use crate::alerts::Speaker;
use crate::terminal_view::SharedTerminal;

/// What the terminal of such a tab takes from its session.
pub(super) fn offers(saved: &SavedTab) -> Offers {
    let programs = match saved {
        SavedTab::Local(_) => Programs::Ignore,
        SavedTab::Tmux { .. } => Programs::Drop,
        _ => Programs::Answer,
    };
    Offers {
        clipboard: programs != Programs::Ignore,
        programs,
        messages: true,
    }
}

impl SessionTab {
    /// The last report of the agent. None: there is no agent, or the tab shows a session of tmux.
    /// Only `MainWindow::agent_reported` brings a new one: `mrx_agent::Pane::update` is for that
    /// moment, not for each look.
    pub fn agent(&self) -> Option<&(Agent, Raw)> {
        self.agent.as_ref()
    }

    /// Where to wait for the next report.
    pub fn terminal(&self) -> Arc<SharedTerminal> {
        self.shared.clone()
    }

    pub fn take_report(&mut self) {
        self.agent = self.shared.agent.raw();
    }

    /// What its program shows now. Never in a log.
    pub fn live_text(&self) -> String {
        self.shared.model.lock().live_text()
    }

    /// A new session comes to its terminal.
    pub(super) fn begin(&mut self) {
        self.attempt += 1;
        // Of a program of the last one.
        self.shared.agent.take_message();
    }

    /// Whose messages come from it now.
    pub fn speaker(&self) -> Speaker {
        Speaker {
            tab: self.id,
            attempt: self.attempt,
            session: self.session_key(),
        }
    }

    /// Its connection is over, or it is for something else now.
    pub(super) fn forget_agent(&mut self) {
        self.shared.agent.clear();
        self.agent = None;
    }

    /// Before the client of tmux writes to the terminal.
    pub fn leave_agents_to_tmux(&mut self) {
        self.shared.is_for_tmux();
        self.agent = None;
    }
}

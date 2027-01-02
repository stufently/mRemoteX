//! What a row or a tab says about one agent or several.

use gpui_kit::SharedString;
use mrx_agent::{Status, summary};

use super::InPane;
use super::entry::Sign;
use crate::strings;
use crate::visible::visible_text;

#[derive(Clone, PartialEq, Eq)]
pub struct Mark {
    pub status: Status,
    /// Pale on the screen.
    pub guess: bool,
    /// One line, for a screen reader.
    pub words: SharedString,
    /// Under the pointer.
    pub hint: SharedString,
}

impl Mark {
    pub fn of(sign: &Sign) -> Self {
        let shown = &sign.shown;
        Self {
            status: shown.status,
            guess: shown.guess,
            words: words(sign).into(),
            hint: hint(sign).into(),
        }
    }

    /// For what stands for all agents under it.
    pub fn of_all((status, guess): (Status, bool)) -> Self {
        let words: SharedString = strings::agents_are(status, guess).into();
        Self {
            status,
            guess,
            hint: words.clone(),
            words,
        }
    }

    /// For what stands for others: also who waits there and where.
    pub fn with_places(self, places: &[String]) -> Self {
        Self {
            hint: strings::in_lines(&self.words, places).into(),
            ..self
        }
    }

    /// The same as being in `Agents::waiting`, there perhaps as the pane that the tab has inside: a
    /// question that is not counted any more is a guess.
    pub fn surely_waits(&self) -> bool {
        matches!(self.status, Status::NeedsInput(_)) && !self.guess
    }

    pub fn of_session(agents: &[InPane]) -> Option<Self> {
        if let [only] = agents {
            return Some(Self::of(&only.sign));
        }
        let all = summary(agents.iter().map(|agent| &agent.sign.shown))?;
        let hints: Vec<_> = agents.iter().map(|agent| hint(&agent.sign)).collect();
        Some(Self {
            hint: hints.join("\n").into(),
            ..Self::of_all(all)
        })
    }
}

fn words(sign: &Sign) -> String {
    let shown = &sign.shown;
    strings::agent_is(shown.agent, shown.status, shown.guess)
}

/// Also when it was done, and what the agent has written. That comes from outside.
fn hint(sign: &Sign) -> String {
    let mut hint = words(sign);
    if let Some(ended) = sign.ended {
        hint = strings::agent_ended(&hint, ended);
    }
    if let Some(message) = &sign.shown.message {
        hint = format!("{hint}\n{}", visible_text(message));
    }
    hint
}

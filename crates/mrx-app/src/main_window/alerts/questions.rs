//! Which question each notification is about, and what its buttons mean.

use std::collections::BTreeMap;

use gpui_kit::SystemNotificationAction;
use mrx_agent::PaneId;
use mrx_agent::dialog::{Dialog, Region};
use mrx_core::{Account, Agent};
use mrx_tmux::ask;

use crate::agents::waiting::Place;
use crate::alerts::asked;
use crate::strings;
use crate::tmux::new_mark;

/// The button that only opens the agent.
pub const OPEN: &str = "open";
/// So many questions are remembered after their notifications.
const MOST: usize = 50;

/// The questions of the notifications, by number.
#[derive(Default)]
pub struct Questions(BTreeMap<u64, Question>);

struct Question {
    /// Nobody else knows it. The numbers begin anew with each start of the program.
    secret: String,
    place: Place,
    state: State,
}

enum State {
    Open(Box<Asked>),
    /// A person has pressed a button.
    Answered,
    /// It was taken away.
    Over,
}

/// What a press needs. Never in a log.
pub struct Asked {
    pub agent: Agent,
    pub who: Who,
    pub dialog: Region,
    digits: Vec<u8>,
}

/// Who asks.
#[derive(Clone)]
pub enum Who {
    Pane {
        pane: PaneId,
        account: Account,
        who: ask::Who,
    },
    Tab {
        id: u64,
        attempt: u64,
        question: u64,
    },
}

/// What a press means.
pub enum Press {
    Answer(Box<Asked>, u8),
    /// It was pressed before.
    Again,
    /// It is about something else by now. None: nobody knows where that was.
    Changed(Option<Place>),
}

impl Questions {
    /// Gives the buttons.
    pub fn add(
        &mut self,
        number: u64,
        (agent, place, who): (Agent, Place, Who),
        dialog: Dialog,
    ) -> Vec<SystemNotificationAction> {
        let open = SystemNotificationAction {
            id: OPEN.into(),
            label: strings::OPEN_AGENT.into(),
        };
        let buttons = asked::buttons(&dialog);
        let Some(secret) = new_mark().filter(|_| !buttons.is_empty()) else {
            return vec![open];
        };
        let secret = secret.as_str().to_owned();
        let asked = Asked {
            agent,
            who,
            dialog: dialog.region,
            digits: buttons.iter().map(|(digit, _)| *digit).collect(),
        };
        let answers = buttons.into_iter();
        let answers = answers.map(|(digit, label)| SystemNotificationAction {
            id: format!("{secret}:{digit}").into(),
            label: label.into(),
        });
        let actions = answers.chain([open]).collect();
        self.0.insert(
            number,
            Question {
                secret,
                place,
                state: State::Open(Box::new(asked)),
            },
        );
        while self.0.len() > MOST {
            self.0.pop_first();
        }
        actions
    }

    /// The notification is gone without an answer.
    pub fn end(&mut self, number: u64) {
        if let Some(question) = self.0.get_mut(&number)
            && let State::Open(_) = question.state
        {
            question.state = State::Over;
        }
    }

    pub fn press(&mut self, number: Option<u64>, action: &str) -> Press {
        let question = number.and_then(|number| self.0.get_mut(&number));
        let pressed = question.and_then(|question| {
            let digit = action.strip_prefix(&question.secret)?.strip_prefix(':')?;
            Some((question, digit.parse().ok()?))
        });
        let Some((question, digit)) = pressed else {
            return Press::Changed(None);
        };
        match std::mem::replace(&mut question.state, State::Over) {
            State::Open(asked) if asked.digits.contains(&digit) => {
                question.state = State::Answered;
                Press::Answer(asked, digit)
            }
            State::Answered => {
                question.state = State::Answered;
                Press::Again
            }
            State::Open(_) | State::Over => Press::Changed(Some(question.place)),
        }
    }
}

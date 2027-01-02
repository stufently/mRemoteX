//! The text of a notification comes from the screen of its agent: the question, or the last answer.
//! The screen is read once, when the notification is due, and only for its text. What the agent does is
//! never taken from there.

use std::time::Duration;

use gpui_kit::{Context, Task, Window};
use mrx_agent::dialog::Dialog;
use mrx_agent::{PaneId, dialog, said};
use mrx_core::Agent;
use mrx_ssh::ExecLimits;
use mrx_term::Message;
use mrx_tmux::ask;

use super::questions::Who;
use crate::agents::waiting::Place;
use crate::alerts::{About, Alert, Kind, News, asked};
use crate::main_window::MainWindow;
use crate::settings;
use crate::tmux::{POLL_LIMITS, new_mark};

/// A notification does not wait longer for its text.
const LIMIT: Duration = Duration::from_secs(2);
const LIMITS: ExecLimits = ExecLimits {
    time: LIMIT,
    ..POLL_LIMITS
};

/// An alert that waits for its text.
pub(super) struct Reading {
    alert: Alert,
    /// Of the program, if it is about one.
    message: Option<Message>,
    agent: Agent,
    _answer: Task<()>,
    _limit: Task<()>,
}

/// The screen of an agent. Never in a log.
pub(super) struct Seen {
    screen: String,
    /// Who asks there, if that is sure.
    who: Option<Who>,
    /// Also if nobody can answer from here: it surely asks.
    asks: bool,
}

/// What a notification says and offers.
enum Found {
    Text(String),
    /// The agent surely waits with this.
    Question(Dialog),
}

impl Seen {
    fn find(&self, news: &News, agent: Agent) -> Option<Found> {
        let dialog = || dialog::parse(agent, &self.screen);
        let said = || said::said(agent, &self.screen).map(Found::Text);
        let kind = match news {
            News::Agents(about) => about.first()?.kind,
            // Nobody knows what it does, so it can be either. A question has no buttons then.
            News::Message(_) => {
                let asks = dialog().map(|dialog| Found::Text(asked::text_of(&dialog)));
                return asks.or_else(said);
            }
        };
        match kind {
            // It can have another question by now, or none.
            Kind::Waits => dialog().filter(|_| self.asks).map(Found::Question),
            Kind::Ended { .. } => said(),
        }
    }
}

impl MainWindow {
    /// Shows the alert, with the text of the agent if that can be read in time.
    pub(super) fn tell(
        &mut self,
        alert: Alert,
        message: Option<Message>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        match self.to_read(&alert.news, cx) {
            Some((agent, Place::Tab(id))) => {
                let tab = self.tabs.iter().find(|tab| tab.id == id);
                let seen = tab.map(|tab| {
                    let (screen, question) = tab.screen_of(agent);
                    Seen {
                        screen,
                        who: question.map(|question| Who::Tab {
                            id,
                            attempt: tab.attempt,
                            question,
                        }),
                        asks: question.is_some(),
                    }
                });
                self.show_alert(&alert, message.as_ref(), agent, seen, cx);
            }
            Some((agent, Place::Pane(pane))) => {
                let number = alert.number;
                let limit = cx.background_executor().timer(LIMIT);
                let limit = cx.spawn(async move |main, cx| {
                    limit.await;
                    let _ = main.update(cx, |main, cx| main.is_read(number, None, cx));
                });
                let reading = Reading {
                    alert,
                    message,
                    agent,
                    _answer: self.read_pane(number, agent, pane, window, cx),
                    _limit: limit,
                };
                self.telling.reading.insert(number, reading);
            }
            None => {
                let text = self.text_of_alert(&alert.news, message.as_ref(), None, cx);
                self.show(alert.number, text, Vec::new(), cx);
            }
        }
    }

    /// Whose screen has the text. None: there is none to read, or the agent has written one itself.
    fn to_read(&self, news: &News, cx: &Context<Self>) -> Option<(Agent, Place)> {
        if !settings::current(cx).notify_text {
            return None;
        }
        let agents = self.stage.agents()?.read(cx);
        let (agent, place) = match news {
            News::Agents(about) => {
                let [about] = &about[..] else {
                    return None;
                };
                let has_text = self.own_text(about, cx).is_some();
                if has_text && about.kind != Kind::Waits {
                    return None;
                }
                (about.agent, about.place)
            }
            News::Message(speaker) => agents.silent_in(speaker.tab, cx)?,
        };
        dialog::can_read(agent).then_some((agent, place))
    }

    fn read_pane(
        &self,
        number: u64,
        agent: Agent,
        pane: PaneId,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let printed = self
            .stage
            .sessions()
            .zip(new_mark())
            .and_then(|(sessions, mark)| {
                let account = sessions.read(cx).account(pane.server)?.clone();
                let script = ask::script(&in_tmux(pane), &mark);
                let printed = sessions.update(cx, |sessions, cx| {
                    sessions.run(pane.server, &account, script, LIMITS, cx)
                });
                Some((mark, account, printed))
            });
        cx.spawn_in(window, async move |main, cx| {
            let seen = match printed {
                Some((mark, account, printed)) => {
                    let printed = printed.await.ok().and_then(Result::ok);
                    let look = printed.and_then(|text| ask::read(&in_tmux(pane), &mark, &text));
                    look.map(|look| {
                        let asks = look.who.asks(agent);
                        let who = look.who;
                        Seen {
                            screen: look.screen,
                            who: (asks && look.can_compare).then_some(Who::Pane {
                                pane,
                                account,
                                who,
                            }),
                            asks,
                        }
                    })
                }
                None => None,
            };
            let _ = main.update(cx, |main, cx| main.is_read(number, seen, cx));
        })
    }

    /// Or nothing was read in time. Only the first one counts.
    fn is_read(&mut self, number: u64, seen: Option<Seen>, cx: &mut Context<Self>) {
        let Some(reading) = self.telling.reading.remove(&number) else {
            return;
        };
        let Reading {
            alert,
            message,
            agent,
            ..
        } = &reading;
        // The box can have gone off since.
        let seen = seen.filter(|_| settings::current(cx).notify_text);
        self.show_alert(alert, message.as_ref(), *agent, seen, cx);
    }

    fn show_alert(
        &mut self,
        alert: &Alert,
        message: Option<&Message>,
        agent: Agent,
        seen: Option<Seen>,
        cx: &mut Context<Self>,
    ) {
        let found = seen.as_ref().and_then(|seen| seen.find(&alert.news, agent));
        let (text, dialog) = match found {
            Some(Found::Text(text)) => (Some(text), None),
            Some(Found::Question(dialog)) => (Some(asked::text_of(&dialog)), Some(dialog)),
            None => (None, None),
        };
        let text = self.text_of_alert(&alert.news, message, text, cx);
        let place = match &alert.news {
            News::Agents(about) => about.first().map(|about| about.place),
            News::Message(_) => None,
        };
        let who = seen.and_then(|seen| seen.who);
        let is_wanted = settings::current(cx).notify_answer;
        let actions = match (dialog.filter(|_| is_wanted), place, who) {
            (Some(dialog), Some(place), Some(who)) => {
                let questions = &mut self.telling.questions;
                questions.add(alert.number, (agent, place, who), dialog)
            }
            _ => Vec::new(),
        };
        self.show(alert.number, text, actions, cx);
    }

    /// What the agent there has written about what it does now.
    pub(super) fn own_text(&self, about: &About, cx: &Context<Self>) -> Option<String> {
        let now = cx.background_executor().now();
        let text = self.stage.agents()?.read(cx).message_at(about.place, now)?;
        let is_wanted = settings::current(cx).notify_text && !text.trim().is_empty();
        is_wanted.then_some(text)
    }
}

pub(super) fn in_tmux(pane: PaneId) -> ask::Pane {
    ask::Pane {
        server_pid: pane.server_pid,
        server_start: pane.server_start,
        pane: pane.pane,
    }
}

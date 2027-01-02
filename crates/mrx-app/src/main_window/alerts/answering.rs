//! The buttons of a notification that answer an agent. Only a person presses them, and a press sends one
//! key at most: to the same agent, with the same question on its screen. Windows keeps notifications for
//! days, also after the end of the program, so each press is checked anew.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_core::Agent;
use mrx_ssh::ExecError;
use mrx_tmux::ask::{self, Pressed};

use super::questions::{Asked, Press, Who};
use super::reading::in_tmux;
use crate::agents::waiting::Place;
use crate::main_window::MainWindow;
use crate::tmux::{POLL_LIMITS, new_mark};
use crate::{readable, settings, strings};

impl MainWindow {
    /// A person has pressed a button with an answer.
    pub(super) fn alert_answered(
        &mut self,
        tag: &str,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = settings::current(cx);
        // Windows still has the buttons from before.
        if !settings.notify_answer || !settings.notify_text {
            return self.alert_clicked(tag, window, cx);
        }
        self.telling.clicks += 1;
        let number = tag.parse().ok();
        match self.telling.questions.press(number, action) {
            Press::Answer(asked, digit) => {
                cx.dismiss_system_notification(tag).detach();
                let alert = number.and_then(|number| self.telling.alerts.clicked(number));
                // It was taken away at this moment.
                if alert.is_some() {
                    self.send_answer(*asked, digit, window, cx);
                }
            }
            Press::Again => {}
            Press::Changed(place) => {
                self.answer_failed(place, strings::QUESTION_CHANGED, window, cx);
            }
        }
    }

    fn send_answer(
        &mut self,
        asked: Asked,
        digit: u8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (pane, account, who) = match asked.who {
            Who::Pane { pane, account, who } => (pane, account, who),
            Who::Tab {
                id,
                attempt,
                question,
            } => {
                let is_sent = self.tabs.iter().any(|tab| {
                    let is_its = tab.id == id && tab.attempt == attempt;
                    is_its && tab.answer(asked.agent, question, &asked.dialog, digit)
                });
                let place = Place::Tab(id);
                return match is_sent {
                    true => self.is_answered(asked.agent, place, cx),
                    false => {
                        self.answer_failed(Some(place), strings::QUESTION_CHANGED, window, cx);
                    }
                };
            }
        };
        let mark = new_mark();
        let script = mark
            .as_ref()
            .and_then(|mark| ask::press(&in_tmux(pane), &who, &asked.dialog, digit, mark));
        let sessions = self.stage.sessions();
        let (Some(mark), Some(script), Some(sessions)) = (mark, script, sessions) else {
            let place = Some(Place::Pane(pane));
            return self.answer_failed(place, strings::ANSWER_NOT_SENT, window, cx);
        };
        let printed = sessions.update(cx, |sessions, cx| {
            sessions.run(pane.server, &account, script, POLL_LIMITS, cx)
        });
        cx.spawn_in(window, async move |main, cx| {
            let problem = match printed.await.unwrap_or(Err(ExecError::Lost)) {
                Ok(text) => match ask::pressed(&mark, &text) {
                    Pressed::Sent => None,
                    Pressed::Changed => Some(strings::QUESTION_CHANGED),
                    Pressed::Failed => Some(strings::ANSWER_UNKNOWN),
                },
                // Only this one says that nothing has run.
                Err(ExecError::NoChannel) => Some(strings::ANSWER_NOT_SENT),
                Err(_) => Some(strings::ANSWER_UNKNOWN),
            };
            let place = Place::Pane(pane);
            let _ = main.update_in(cx, |main, window, cx| match problem {
                None => main.is_answered(asked.agent, place, cx),
                Some(problem) => main.answer_failed(Some(place), problem, window, cx),
            });
        })
        .detach();
    }

    /// As if the person had typed it there. Qwen can ask twice at once and says nothing between the
    /// answers, so it waits until it says something else.
    fn is_answered(&self, agent: Agent, place: Place, cx: &mut Context<Self>) {
        if let Some(agents) = self.stage.agents().filter(|_| agent != Agent::Qwen) {
            agents.update(cx, |agents, cx| agents.answered(place, cx));
        }
    }

    /// The person believes that the agent goes on, so the window says why it does not.
    fn answer_failed(
        &mut self,
        place: Option<Place>,
        problem: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.activate_window();
        let target = place.and_then(|place| self.target_of_place(place, cx));
        // An open question is about something else.
        if let Some(target) = target.filter(|_| !window.has_active_dialog(cx)) {
            self.go_to_agent(target, window, cx);
        }
        window.push_notification(readable::info(problem), cx);
    }
}

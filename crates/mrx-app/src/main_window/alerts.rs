//! Notifications and the number on the taskbar button.

mod answering;
mod clicked;
mod questions;
mod reading;
mod report;
mod telling;
mod words;

use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{App, Context, SystemNotification, SystemNotificationAction, Window};
use mrx_term::Message;

use super::MainWindow;
use crate::alerts::{News, Now, Speaker, System, Wanted};
use crate::session_tab::SessionTab;
use crate::settings;
pub(super) use telling::Telling;

fn wanted(cx: &App) -> Wanted {
    let settings = settings::current(cx);
    let is_on = settings.notifications;
    Wanted {
        waiting: is_on,
        ended: is_on && settings.notify_ended,
        messages: is_on && settings.notify_messages,
    }
}

impl MainWindow {
    /// Hears of clicks on alerts, of new taskbar buttons and of the settings.
    pub(super) fn begin_alerts(
        system: &Rc<dyn System>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (main, handle) = (cx.weak_entity(), window.window_handle());
        cx.on_system_notification_response(move |response, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                main.update(cx, |main, cx| {
                    let (tag, action) = (&response.tag, response.action_id.as_deref());
                    match action.filter(|action| *action != questions::OPEN) {
                        Some(action) => main.alert_answered(tag, action, window, cx),
                        None => main.alert_clicked(tag, window, cx),
                    }
                })
            });
        });
        // Somebody can come back from the settings of Windows.
        cx.observe_window_activation(window, |main, window, cx| {
            if window.is_window_active() && main.stage.agents().is_some() {
                main.telling.ask(cx);
            }
        })
        .detach();
        let changed = |main: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            main.telling.ask(cx);
            main.update_alerts(window, cx);
        };
        settings::follow_value(wanted, changed, window, cx);
        if let Some(mut buttons) = system.new_buttons() {
            cx.spawn_in(window, async move |main, cx| {
                while buttons.recv().await.is_some() {
                    let _ = main.update_in(cx, |main, window, cx| {
                        let telling = &mut main.telling;
                        telling.new_buttons += 1;
                        telling.badge.show_again(&*telling.system, window, cx);
                    });
                }
            })
            .detach();
        }
    }

    /// A program in this tab tells the person something.
    pub(super) fn message_arrived(
        &mut self,
        id: u64,
        message: Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        self.telling.alerts.message(tab.speaker());
        self.telling.messages.insert(id, message);
        self.update_alerts(window, cx);
    }

    /// Call it after each change of the agents, of what is on the screen, of the tabs and of the
    /// settings.
    pub(super) fn update_alerts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(agents) = self.stage.agents().map(|agents| agents.read(cx)) else {
            return;
        };
        let (waiting, unheard) = (agents.waiting(), agents.unheard());
        let tabs = self.tabs.iter().filter(|tab| !self.has_status(tab, cx));
        let speaking: Vec<_> = tabs.map(SessionTab::speaker).collect();
        let now = Now {
            waiting: &waiting,
            ended: agents.ended(),
            unheard: &unheard,
            looked_at: agents.looked_at(),
            speaking: &speaking,
            wanted: wanted(cx),
            now: cx.background_executor().now(),
        };
        let telling = &mut self.telling;
        telling
            .badge
            .set(waiting.len(), &*telling.system, window, cx);
        if now.wanted.waiting && (agents.is_any() || !telling.messages.is_empty()) {
            telling.prepare(cx);
        }
        let decision = telling.alerts.decide(&now);
        let (next, now) = (telling.alerts.next(&now), now.now);
        for number in decision.take_away {
            telling.reading.remove(&number);
            telling.questions.end(number);
            cx.dismiss_system_notification(&number.to_string()).detach();
        }
        let is_new = !decision.show.is_empty();
        if is_new {
            telling.clear_at_the_end(cx);
            if !window.is_window_active() {
                telling.system.flash(window);
            }
        }
        for alert in decision.show {
            let message = match &alert.news {
                News::Agents(_) => None,
                News::Message(Speaker { tab, .. }) => match self.telling.messages.remove(tab) {
                    None => continue,
                    message => message,
                },
            };
            self.tell(alert, message, window, cx);
        }
        let telling = &mut self.telling;
        let alerts = &telling.alerts;
        telling.messages.retain(|tab, _| alerts.needs_message(*tab));
        if is_new {
            telling.ask(cx);
        }
        self.wait_for_alerts(next, now, window, cx);
    }

    fn show(
        &mut self,
        number: u64,
        (title, body): (String, String),
        actions: Vec<SystemNotificationAction>,
        cx: &mut Context<Self>,
    ) {
        self.telling.asked += 1;
        cx.show_system_notification(SystemNotification {
            tag: number.to_string().into(),
            title: title.into(),
            body: body.into(),
            actions,
        });
    }

    /// A question that lasts brings no news by itself.
    fn wait_for_alerts(
        &mut self,
        next: Option<Instant>,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if next == self.telling.timer.as_ref().map(|(then, _)| *then) {
            return;
        }
        self.telling.timer = next.map(|then| {
            let timer = cx.background_executor().timer(then - now);
            let task = cx.spawn_in(window, async move |main, cx| {
                timer.await;
                let _ = main.update_in(cx, |main, window, cx| {
                    main.telling.timer = None;
                    main.update_alerts(window, cx);
                });
            });
            (then, task)
        });
    }
}

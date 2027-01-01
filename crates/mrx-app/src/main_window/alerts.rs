//! Notifications and the number on the taskbar button.

mod taskbar;
mod words;

use std::rc::Rc;
use std::time::Instant;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, SystemNotification, Task, Window};

use super::MainWindow;
use super::agents::AgentTarget;
use crate::agents::waiting::Place;
use crate::alerts::{Alert, Alerts, Badge, Now, System};
use crate::{readable, settings, strings};

pub(super) struct Telling {
    alerts: Alerts,
    badge: Badge,
    /// How many taskbar buttons Windows has made.
    new_buttons: u32,
    system: Rc<dyn System>,
    /// For the next question that has lasted long enough.
    timer: Option<(Instant, Task<()>)>,
    is_prepared: bool,
    has_shown: bool,
}

impl Telling {
    pub(super) fn new(system: Rc<dyn System>) -> Self {
        Self {
            alerts: Alerts::default(),
            badge: Badge::default(),
            new_buttons: 0,
            system,
            timer: None,
            is_prepared: false,
            has_shown: false,
        }
    }

    /// A program that has crashed leaves its alerts. Call it when the data is open: a second copy,
    /// which never gets there, must not touch those of the first.
    pub(super) fn clear_old(&self, cx: &App) {
        self.system.clear(cx).detach();
    }

    /// As soon as an agent waits, also while somebody is there: whoever leaves the window later is
    /// called at once, and Windows reads the icon then.
    fn prepare(&mut self, cx: &App) {
        if !self.is_prepared {
            self.is_prepared = true;
            self.system.prepare(cx);
        }
    }

    /// With the first alert.
    fn clear_at_the_end(&mut self, cx: &App) {
        if !self.has_shown {
            self.has_shown = true;
            let system = self.system.clone();
            cx.on_app_quit(move |cx| system.clear(cx)).detach();
        }
    }
}

impl MainWindow {
    /// Hears of clicks on alerts, of new taskbar buttons and of what changes an alert.
    pub(super) fn begin_alerts(
        system: &Rc<dyn System>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (main, handle) = (cx.weak_entity(), window.window_handle());
        cx.on_system_notification_response(move |response, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                main.update(cx, |main, cx| main.alert_clicked(&response.tag, window, cx))
            });
        });
        cx.observe_window_activation(window, Self::update_alerts)
            .detach();
        let is_on = |cx: &App| settings::current(cx).notifications;
        settings::follow_value(is_on, Self::update_alerts, window, cx);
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

    /// Call it after each change of the agents, of the active window and of the settings.
    pub(super) fn update_alerts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(agents) = self.stage.agents().map(|agents| agents.read(cx)) else {
            return;
        };
        let (waiting, unheard) = (agents.waiting(), agents.unheard());
        let now = Now {
            waiting: &waiting,
            unheard: &unheard,
            is_window_active: window.is_window_active(),
            is_on: settings::current(cx).notifications,
            now: cx.background_executor().now(),
        };
        let telling = &mut self.telling;
        telling
            .badge
            .set(waiting.len(), &*telling.system, window, cx);
        if now.is_on && !waiting.is_empty() {
            telling.prepare(cx);
        }
        let decision = telling.alerts.decide(&now);
        let next = telling.alerts.next(&now);
        for number in decision.take_away {
            cx.dismiss_system_notification(&number.to_string()).detach();
        }
        if !decision.show.is_empty() {
            telling.clear_at_the_end(cx);
            telling.system.flash(window);
        }
        for alert in decision.show {
            let (title, body) = self.alert_text(&alert, cx);
            cx.show_system_notification(SystemNotification {
                tag: alert.number.to_string().into(),
                title: title.into(),
                body: body.into(),
                actions: Vec::new(),
            });
        }
        self.wait_for_alerts(next, now.now, window, cx);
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

    fn alert_clicked(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.activate_window();
        cx.dismiss_system_notification(tag).detach();
        let number = tag.parse().ok();
        let alert = number.and_then(|number| self.telling.alerts.clicked(number));
        // An open question is about something else.
        if window.has_active_dialog(cx) {
            return window.push_notification(readable::info(strings::ALERT_BEHIND_DIALOG), cx);
        }
        match alert.and_then(|alert| self.target_of_alert(&alert, cx)) {
            Some(target) => self.go_to_agent(target, window, cx),
            None => window.push_notification(readable::info(strings::ALERT_AGENT_GONE), cx),
        }
    }

    /// The one that waits longest now.
    fn target_of_alert(&self, alert: &Alert, cx: &Context<Self>) -> Option<AgentTarget> {
        let waiting = self.stage.agents()?.read(cx).waiting();
        let mut waiting = waiting.iter();
        let next = waiting.find(|agent| alert.about.iter().any(|about| about.is_about(agent)));
        let place = next.map(|agent| agent.place);
        match place.or(alert.about.first().map(|about| about.place))? {
            Place::Pane(pane) => self.target_of(pane, cx),
            Place::Tab(id) => {
                let mut tabs = self.tabs.iter();
                tabs.any(|tab| tab.id == id).then_some(AgentTarget::Tab(id))
            }
        }
    }
}

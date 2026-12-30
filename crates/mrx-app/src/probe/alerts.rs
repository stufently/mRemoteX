//! The alerts of the probe, from the button to the click on one of them.

use std::time::Duration;

use gpui_kit::{Context, SharedString, SystemNotification, Task, Window};

use super::system::System;
use super::window::Probe;
use crate::strings;

/// Time to go to another window.
pub const LATER: Duration = Duration::from_secs(10);
/// The alert has gone from the corner of the screen by then.
const KEPT_AFTER: Duration = Duration::from_secs(8);
const FRONT_AFTER: Duration = Duration::from_secs(1);

/// The names of our alerts are this and a number.
const TAG: &str = "probe-";

impl Probe {
    pub(super) fn alert(&mut self, after: Duration, window: &mut Window, cx: &mut Context<Self>) {
        self.alerts += 1;
        let number = self.alerts;
        if after.is_zero() {
            return self.show_alert(number, window, cx);
        }
        self.note(&strings::alert_comes(number, after.as_secs()), cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(after).await;
            this.update_in(cx, |this, window, cx| this.show_alert(number, window, cx))
        })
        .detach();
    }

    fn show_alert(&mut self, number: u32, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_cleaned {
            return self.note(&strings::alert_dropped(number), cx);
        }
        cx.show_system_notification(SystemNotification {
            tag: tag(number),
            title: strings::ALERT_TITLE.into(),
            body: strings::alert_text(number).into(),
            actions: Vec::new(),
        });
        let sent = strings::alert_sent(number, self.has_activator, window.is_window_active());
        self.note(&sent, cx);
        let kept = move |system: &dyn System| strings::alerts_kept(number, system.kept());
        self.ask(KEPT_AFTER, kept, cx);
    }

    pub(super) fn clicked(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let alert = tag.strip_prefix(TAG).unwrap_or(tag);
        self.note(
            &strings::alert_clicked(alert, window.is_window_active()),
            cx,
        );
        window.activate_window();
        let front = |system: &dyn System| strings::in_front(system.is_in_front());
        self.ask(FRONT_AFTER, front, cx);
    }

    pub(super) fn take_away(&mut self, cx: &mut Context<Self>) {
        for gone in self.dismiss(cx) {
            gone.detach();
        }
        self.note(strings::ALERTS_TAKEN_AWAY, cx);
    }

    fn dismiss(&self, cx: &Context<Self>) -> Vec<Task<()>> {
        let tags = (1..=self.alerts).map(tag);
        tags.map(|tag| cx.dismiss_system_notification(&tag))
            .collect()
    }

    /// First the alerts: Windows needs the name of the program to take them away.
    pub(super) fn clean(&mut self, cx: &mut Context<Self>) {
        self.is_cleaned = true;
        let (alerts, system) = (self.dismiss(cx), self.system.clone());
        cx.spawn(async move |this, cx| {
            for gone in alerts {
                gone.await;
            }
            let result = system.clean();
            let _ = this.update(cx, |this, cx| {
                this.has_activator = this.system.has_activator();
                match result {
                    Ok(()) => this.note(strings::PROBE_CLEANED, cx),
                    Err(error) => {
                        this.is_cleaned = false;
                        this.note(&strings::not_cleaned(&error), cx);
                    }
                }
            });
        })
        .detach();
    }
}

fn tag(number: u32) -> SharedString {
    format!("{TAG}{number}").into()
}

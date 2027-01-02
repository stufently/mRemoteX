//! What the window asks of the system for an alert, without Windows.

use std::cell::{Cell, RefCell};

use gpui_kit::{SystemNotificationResponse, Task, VisualTestContext};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::*;
use crate::alerts::{Outcome, Permission, System, Told};

pub struct TestSystem {
    pub prepared: Cell<u32>,
    pub flashes: Cell<u32>,
    pub numbers: RefCell<Vec<usize>>,
    /// What Windows would say to each of them.
    pub outcome: Cell<Outcome>,
    /// What Windows says about notifications.
    pub permission: Cell<Permission>,
    /// How often it was asked.
    pub asked: Cell<u32>,
    pub cleared: Cell<u32>,
    pub new_button: UnboundedSender<()>,
    buttons: RefCell<Option<UnboundedReceiver<()>>>,
}

impl Default for TestSystem {
    fn default() -> Self {
        let (new_button, buttons) = unbounded_channel();
        Self {
            prepared: Cell::default(),
            flashes: Cell::default(),
            numbers: RefCell::default(),
            outcome: Cell::new(Outcome::Shown),
            permission: Cell::new(Permission::Given),
            asked: Cell::default(),
            cleared: Cell::default(),
            new_button,
            buttons: RefCell::new(Some(buttons)),
        }
    }
}

impl System for TestSystem {
    fn prepare(&self, _: &App) {
        self.prepared.set(self.prepared.get() + 1);
    }

    fn flash(&self, _: &Window) {
        self.flashes.set(self.flashes.get() + 1);
    }

    fn show_number(&self, count: usize, _: &Window, _: &App) {
        self.numbers.borrow_mut().push(count);
    }

    fn told(&self) -> Told {
        let numbers = self.numbers.borrow();
        numbers.last().map_or_else(Told::default, |count| Told {
            count: *count,
            outcome: self.outcome.get(),
            calls: numbers.len() as u32,
        })
    }

    fn new_buttons(&self) -> Option<UnboundedReceiver<()>> {
        self.buttons.take()
    }

    fn permission(&self, _: &App) -> Task<Permission> {
        self.asked.set(self.asked.get() + 1);
        Task::ready(self.permission.get())
    }

    fn clear(&self, _: &App) -> Task<()> {
        self.cleared.set(self.cleared.get() + 1);
        Task::ready(())
    }
}

impl Fixture {
    /// The user goes to another program.
    pub fn leave_window(&self, cx: &mut TestAppContext) {
        VisualTestContext::from_window(self.window, cx).deactivate_window();
        cx.run_until_parked();
    }

    pub fn click_alert(&self, tag: &str, cx: &mut TestAppContext) {
        self.respond(tag, None, cx);
    }

    /// What Windows says of a click or of a button.
    pub fn respond(&self, tag: &str, action: Option<&str>, cx: &mut TestAppContext) {
        cx.simulate_system_notification_response(SystemNotificationResponse {
            tag: tag.to_owned().into(),
            action_id: action.map(|action| action.to_owned().into()),
        });
        cx.run_until_parked();
    }
}

/// The title and the text of all alerts until now, also of those that are gone.
pub fn alerts(cx: &TestAppContext) -> Vec<(String, String)> {
    let shown = cx.shown_system_notifications().into_iter();
    shown
        .map(|alert| (alert.title.to_string(), alert.body.to_string()))
        .collect()
}

/// The tags of those that are still there.
pub fn there(cx: &TestAppContext) -> Vec<String> {
    let there = cx.delivered_system_notifications().into_iter();
    there.map(|alert| alert.tag.to_string()).collect()
}

/// The buttons of the last alert: what each one is called by us and by Windows.
pub fn buttons(cx: &TestAppContext) -> Vec<(String, String)> {
    let alert = cx.shown_system_notifications().pop().expect("no alert");
    let buttons = alert.actions.iter();
    buttons
        .map(|button| (button.id.to_string(), button.label.to_string()))
        .collect()
}

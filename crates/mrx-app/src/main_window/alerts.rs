//! Notifications and the number on the taskbar button.

use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{Context, Task, Window};

use super::MainWindow;
use crate::alerts::{Alerts, Badge, System};

pub(super) struct Telling {
    alerts: Alerts,
    badge: Badge,
    system: Rc<dyn System>,
    /// For the next question that has lasted long enough.
    timer: Option<(Instant, Task<()>)>,
    has_registered: bool,
}

impl Telling {
    pub(super) fn new(system: Rc<dyn System>) -> Self {
        Self {
            alerts: Alerts::default(),
            badge: Badge::default(),
            system,
            timer: None,
            has_registered: false,
        }
    }
}

impl MainWindow {
    /// Hears of clicks on alerts, of new taskbar buttons and of what changes an alert.
    pub(super) fn begin_alerts(_: &Rc<dyn System>, _: &mut Window, _: &mut Context<Self>) {}

    /// Call it after each change of the agents, of the active window and of the settings.
    pub(super) fn update_alerts(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

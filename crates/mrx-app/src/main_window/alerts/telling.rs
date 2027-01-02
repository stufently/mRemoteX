//! What the window keeps for its alerts.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{App, Task};
use mrx_term::Message;

use super::questions::Questions;
use super::reading::Reading;
use crate::alerts::{Alerts, Badge, System, ask_permission};
use crate::settings;

pub(in crate::main_window) struct Telling {
    pub(super) alerts: Alerts,
    /// The last one of a tab, until there is an alert or no need for one. Never in a log.
    pub(super) messages: BTreeMap<u64, Message>,
    /// By the number of the alert: those that are not shown yet.
    pub(super) reading: BTreeMap<u64, Reading>,
    pub(super) questions: Questions,
    pub(super) badge: Badge,
    /// How many taskbar buttons Windows has made.
    pub(super) new_buttons: u32,
    /// How many alerts Windows was asked to show, and how many clicks it has told of.
    pub(super) asked: u32,
    pub(super) clicks: u32,
    pub(super) system: Rc<dyn System>,
    /// For the next question that has lasted long enough, or message whose pause is over.
    pub(super) timer: Option<(Instant, Task<()>)>,
    is_prepared: bool,
    has_shown: bool,
}

impl Telling {
    pub(in crate::main_window) fn new(system: Rc<dyn System>) -> Self {
        Self {
            alerts: Alerts::default(),
            messages: BTreeMap::new(),
            reading: BTreeMap::new(),
            questions: Questions::default(),
            badge: Badge::default(),
            new_buttons: 0,
            asked: 0,
            clicks: 0,
            system,
            timer: None,
            is_prepared: false,
            has_shown: false,
        }
    }

    /// A program that has crashed leaves its alerts. Call it when the data is open: a second copy,
    /// which never gets there, must not touch those of the first.
    pub(in crate::main_window) fn clear_old(&self, cx: &App) {
        self.system.clear(cx).detach();
        self.ask(cx);
    }

    /// Whether Windows shows our alerts. Whoever wants none is left alone: the program leaves no trace
    /// of its name in Windows then.
    pub(super) fn ask(&self, cx: &App) {
        if settings::current(cx).notifications {
            ask_permission(&self.system, cx);
        }
    }

    /// As soon as there is an agent or a message: an agent that has finished calls at once, and
    /// Windows reads the icon then.
    pub(super) fn prepare(&mut self, cx: &App) {
        if !self.is_prepared {
            self.is_prepared = true;
            self.system.prepare(cx);
        }
    }

    /// With the first alert.
    pub(super) fn clear_at_the_end(&mut self, cx: &App) {
        if !self.has_shown {
            self.has_shown = true;
            let system = self.system.clone();
            cx.on_app_quit(move |cx| system.clear(cx)).detach();
        }
    }
}

//! What the buttons of the probe do.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Task, Window};
use tokio::sync::mpsc::UnboundedReceiver;

use super::journal::{Facts, Journal};
use super::listen::Heard;
use super::system::System;
use crate::{clipboard, readable, strings, system};

const FLASH_AFTER: Duration = Duration::from_secs(5);

pub struct Probe {
    pub(super) system: Rc<dyn System>,
    pub(super) journal: Journal,
    pub(super) alerts: u32,
    number: Option<u32>,
    pub(super) has_activator: bool,
    /// GPUI registers the program only once, so no alert comes after that.
    pub(super) is_cleaned: bool,
    _heard: Task<()>,
}

impl Probe {
    pub fn new(
        system: Rc<dyn System>,
        mut heard: UnboundedReceiver<Heard>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (this, handle) = (cx.weak_entity(), window.window_handle());
        cx.on_system_notification_response(move |response, cx| {
            // The window can be gone.
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| this.clicked(&response.tag, window, cx))
            });
        });
        let heard = cx.spawn_in(window, async move |this, cx| {
            while let Some(heard) = heard.recv().await {
                let update = this.update_in(cx, |this, window, cx| this.hear(heard, window, cx));
                if update.is_err() {
                    return;
                }
            }
        });
        Self {
            has_activator: system.has_activator(),
            system,
            journal: Journal::new(cx.background_executor().now()),
            alerts: 0,
            number: None,
            is_cleaned: false,
            _heard: heard,
        }
    }

    pub(super) fn note(&mut self, text: &str, cx: &mut Context<Self>) {
        self.journal.add(cx.background_executor().now(), text);
        cx.notify();
    }

    /// Windows gives the window its messages while it answers some calls, so these must not run
    /// inside an update: GPUI could not handle the messages.
    pub(super) fn ask(
        &self,
        after: Duration,
        question: impl FnOnce(&dyn System) -> String + 'static,
        cx: &mut Context<Self>,
    ) {
        let system = self.system.clone();
        cx.spawn(async move |this, cx| {
            if !after.is_zero() {
                cx.background_executor().timer(after).await;
            }
            let answer = question(&*system);
            let _ = this.update(cx, |this, cx| this.note(&answer, cx));
        })
        .detach();
    }

    fn hear(&mut self, heard: Heard, window: &mut Window, cx: &mut Context<Self>) {
        match heard {
            Heard::Problem(problem) => self.note(&strings::windows_error(&problem), cx),
            Heard::ButtonCreated { posted } => {
                self.note(&strings::button_created(posted), cx);
                // The new button has no number.
                if self.number.is_some() {
                    self.set_number(self.number, window, cx);
                }
            }
        }
    }

    pub(super) fn set_number(
        &mut self,
        number: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.number = number;
        let scale = window.scale_factor();
        let set = move |system: &dyn System| {
            strings::number_set(number, system.show_number(number, scale))
        };
        self.ask(Duration::ZERO, set, cx);
    }

    pub(super) fn flash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.note(strings::FLASH_COMES, cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(FLASH_AFTER).await;
            this.update_in(cx, |this, window, cx| {
                if window.is_window_active() {
                    return this.note(strings::NO_FLASH, cx);
                }
                window.request_attention();
                this.note(strings::FLASHED, cx);
            })
        })
        .detach();
    }

    pub(super) fn show_setting(&mut self, cx: &mut Context<Self>) {
        let setting = |system: &dyn System| strings::setting_now(&system.setting());
        self.ask(Duration::ZERO, setting, cx);
    }

    pub(super) fn set_activator(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.is_cleaned {
            return;
        }
        let result = self.system.set_activator(on);
        self.has_activator = self.system.has_activator();
        self.note(&strings::activator_set(on, result), cx);
    }

    pub(super) fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let system = self.system.clone();
        cx.spawn_in(window, async move |this, cx| {
            let setting = system.setting();
            this.update_in(cx, |this, window, cx| {
                let report = this.journal.report(&Facts {
                    system: system::os_version(),
                    scale: window.scale_factor(),
                    setting,
                    activator: this.has_activator,
                });
                clipboard::copy(report, window, cx, |window, cx| {
                    window.push_notification(readable::success(strings::RESULT_COPIED), cx);
                });
            })
        })
        .detach();
    }
}

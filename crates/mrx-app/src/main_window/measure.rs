//! The load test and its report.

use std::time::Instant;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Task, Window};

use super::{MainWindow, TICK};
use crate::load_test::{self, Flood, Report};
use crate::memory::memory_usage;
use crate::session_tab::SessionTab;
use crate::{clipboard, readable, strings, system};

impl MainWindow {
    pub(super) fn ticks(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |main, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if main.update(cx, |main, cx| main.tick(cx)).is_err() {
                    break;
                }
            }
        })
    }

    /// Once a second.
    fn tick(&mut self, cx: &mut Context<Self>) {
        self.memory = memory_usage();
        if let (Some(flood), Ok(memory)) = (&mut self.flood, &self.memory) {
            flood.tick(memory.private_bytes, Instant::now());
        }
        for tab in self.tabs.iter_mut() {
            tab.update_title();
        }
        self.name_tabs(cx);
        cx.notify();
    }

    fn is_flooding(&self) -> bool {
        self.flood.as_ref().is_some_and(Flood::is_running)
    }

    pub(super) fn can_fill(&self) -> bool {
        !self.is_flooding() && self.tabs.iter().any(SessionTab::has_shell)
    }

    pub(super) fn can_flood(&self) -> bool {
        !self.is_flooding() && self.tabs.active_tab().is_some_and(SessionTab::has_shell)
    }

    pub(super) fn fill_scrollback(&mut self) {
        if self.can_fill() {
            for tab in self.tabs.iter().filter(|tab| tab.has_shell()) {
                tab.send(load_test::FILL_SCROLLBACK);
            }
        }
    }

    pub(super) fn start_flood(&mut self, cx: &mut Context<Self>) {
        if !self.can_flood() {
            return;
        }
        self.memory = memory_usage();
        if let (Some(tab), Ok(memory)) = (self.tabs.active_tab(), &self.memory) {
            let traffic = tab.traffic.clone();
            let flood = Flood::start(tab.id, traffic, memory.private_bytes, Instant::now());
            self.flood = Some(flood);
            tab.send(load_test::FLOOD);
        }
        cx.notify();
    }

    fn report(&self, scale: f32, cx: &Context<Self>) -> Report {
        let connected = self.tabs.iter().filter(|tab| tab.is_connected());
        Report {
            build: strings::build(),
            system: system::os_version(),
            scale,
            grid: self.grid,
            connected: connected.map(SessionTab::measure).collect(),
            private_bytes: self.memory.as_ref().ok().map(|memory| memory.private_bytes),
            taskbar: self.taskbar(cx),
            notified: self.notified(cx),
            flood: self.flood.as_ref().map(Flood::report),
        }
    }

    pub(super) fn copy_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The report must not catch the hidden terminals before they follow.
        self.settle_tabs(cx);
        self.memory = memory_usage();
        let report = self.report(window.scale_factor(), cx).to_string();
        clipboard::copy(report, window, cx, |window, cx| {
            window.push_notification(readable::notice(strings::REPORT_COPIED), cx);
        });
        cx.notify();
    }
}

//! The load test and its report.

use std::time::Instant;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};

use super::MainWindow;
use crate::load_test::{self, Flood, Report};
use crate::memory::memory_usage;
use crate::session_tab::SessionTab;
use crate::{clipboard, readable, strings, system};

impl MainWindow {
    fn is_flooding(&self) -> bool {
        self.flood.as_ref().is_some_and(Flood::is_running)
    }

    pub(super) fn can_fill(&self) -> bool {
        !self.is_flooding() && self.tabs.iter().any(SessionTab::is_connected)
    }

    pub(super) fn can_flood(&self) -> bool {
        !self.is_flooding() && self.tabs.active_tab().is_some_and(SessionTab::is_connected)
    }

    pub(super) fn fill_scrollback(&mut self) {
        if self.can_fill() {
            for tab in self.tabs.iter().filter(|tab| tab.is_connected()) {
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

    fn report(&self, scale: f32) -> Report {
        let connected = self.tabs.iter().filter(|tab| tab.is_connected());
        Report {
            build: strings::build(),
            system: system::os_version(),
            scale,
            grid: self.grid,
            connected: connected.map(SessionTab::measure).collect(),
            private_bytes: self.memory.as_ref().ok().map(|memory| memory.private_bytes),
            flood: self.flood.as_ref().map(Flood::report),
        }
    }

    pub(super) fn copy_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The report must not catch the hidden terminals before they follow.
        self.settle_tabs(cx);
        self.memory = memory_usage();
        let report = self.report(window.scale_factor()).to_string();
        clipboard::copy(report, window, cx, |window, cx| {
            window.push_notification(readable::notice(strings::REPORT_COPIED), cx);
        });
        cx.notify();
    }
}

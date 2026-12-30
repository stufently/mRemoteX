//! What the window has, for the tests.

use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{App, Entity, TestAppContext, VisualTestContext};
use mrx_ssh::HostKeyStore;

use super::super::MainWindow;
use super::super::stage::Stage;
use super::fixture::Fixture;
use crate::double_click::let_time_pass;
use crate::session_tab::TabState;
use crate::unlock::{StartScreen, Unlock};
use crate::workspace::Workspace;

impl Fixture {
    /// Why nothing can connect, although the data is open.
    pub fn unusable(&self, cx: &TestAppContext) -> Option<String> {
        self.main.read_with(cx, |main, _| match &main.stage {
            Stage::Open { keys, .. } => keys.as_ref().err().map(ToString::to_string),
            Stage::Starting(_) => panic!("the data is not open"),
        })
    }

    pub fn reasons(&self, cx: &TestAppContext) -> Vec<String> {
        self.main.read_with(cx, |main, _| {
            let reasons = main.tabs.iter().filter_map(|tab| match &tab.state {
                TabState::Ended(reason) => Some(reason.to_string()),
                _ => None,
            });
            reasons.collect()
        })
    }

    pub fn keys(&self, cx: &TestAppContext) -> Arc<HostKeyStore> {
        let keys = |main: &MainWindow, _: &App| main.stage.keys().cloned();
        self.main.read_with(cx, keys).expect("no keys")
    }

    pub fn is_open(&self, cx: &TestAppContext) -> bool {
        self.workspace(cx).is_some()
    }

    pub fn workspace(&self, cx: &TestAppContext) -> Option<Entity<Workspace>> {
        let workspace = |main: &MainWindow, _: &App| main.stage.workspace().cloned();
        self.main.read_with(cx, workspace)
    }

    pub fn unlock_view(&self, cx: &TestAppContext) -> Entity<Unlock> {
        self.main.read_with(cx, |main, _| match &main.stage {
            Stage::Starting(unlock) => unlock.clone(),
            Stage::Open { .. } => panic!("the data is open"),
        })
    }

    /// Until the thread of the saver has said what is in the folder.
    pub fn wait_for_an_answer(&self, cx: &mut TestAppContext) {
        let start = Instant::now();
        loop {
            cx.run_until_parked();
            let waiting = self.main.read_with(cx, |main, cx| match &main.stage {
                Stage::Starting(unlock) => matches!(
                    unlock.read(cx).screen,
                    StartScreen::Loading | StartScreen::Locked { busy: true, .. }
                ),
                Stage::Open { .. } => false,
            });
            if !waiting {
                return self.frame(cx);
            }
            assert!(start.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Every text in the window that a screen reader finds.
    pub fn texts(&self, cx: &mut TestAppContext) -> String {
        self.frame(cx);
        self.window(cx, |window, _| {
            let elements = window.elements();
            // A plain text is the value of its element, not its label.
            let texts = elements
                .iter()
                .flat_map(|element| [element.label(), element.value(), element.description()]);
            texts.flatten().collect::<Vec<_>>().join("\n")
        })
    }

    pub fn has(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        self.window(cx, |window, _| window.try_find(id).is_some())
    }

    /// Reads for a moment first: a click on something new does not count.
    pub fn choose(&self, id: &'static str, cx: &mut TestAppContext) {
        let_time_pass();
        self.click(id, cx);
    }

    /// Without a new frame between the clicks.
    pub fn click_at_once(&self, ids: [&'static str; 2], cx: &mut TestAppContext) {
        self.frame(cx);
        self.window(cx, |window, cx| {
            for position in ids.map(|id| window.find(id).bounds().center()) {
                let (button, click_count) = (MouseButton::Left, 1);
                let down = MouseDownEvent {
                    button,
                    position,
                    click_count,
                    ..Default::default()
                };
                let up = MouseUpEvent {
                    button,
                    position,
                    click_count,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseDown(down), cx);
                window.dispatch_event(PlatformInput::MouseUp(up), cx);
            }
        });
    }

    /// Clicks on X. `true`: the window is allowed to go.
    pub fn close(&self, cx: &mut TestAppContext) -> bool {
        VisualTestContext::from_window(self.window, cx).simulate_close()
    }

    pub fn is_gone(&self, cx: &mut TestAppContext) -> bool {
        cx.run_until_parked();
        cx.update_window(self.window, |_, _, _| ()).is_err()
    }
}

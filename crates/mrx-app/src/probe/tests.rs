//! The buttons without Windows: GPUI and `TestSystem` only write down what they are asked.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Entity, SystemNotificationResponse, TestAppContext, VisualTestContext, Window,
};
use tokio::sync::mpsc::UnboundedSender;

use super::listen::Heard;
use super::system::System;
use super::*;

mod buttons;

#[derive(Default)]
struct TestSystem {
    activator: Cell<bool>,
    numbers: RefCell<Vec<Option<u32>>>,
    cleaned: Cell<bool>,
    /// What Windows answers to everything.
    error: Cell<Option<&'static str>>,
}

impl TestSystem {
    fn result<T>(&self, value: T) -> Result<T, Problem> {
        match self.error.get() {
            Some(error) => Err(Problem::new(error)),
            None => Ok(value),
        }
    }
}

impl System for TestSystem {
    fn setting(&self) -> Setting {
        Setting {
            app: self.result("DisabledForUser"),
            user: self.result("busy"),
        }
    }
    fn kept(&self) -> Result<u32, Problem> {
        self.result(7)
    }
    fn show_number(&self, number: Option<u32>, _: f32) -> Result<(), Problem> {
        self.numbers.borrow_mut().push(number);
        self.result(())
    }
    fn is_in_front(&self) -> bool {
        true
    }
    fn has_activator(&self) -> bool {
        self.activator.get()
    }
    fn set_activator(&self, on: bool) -> Result<(), Problem> {
        self.result(())?;
        self.activator.set(on);
        Ok(())
    }
    fn clean(&self) -> Result<(), Problem> {
        self.result(())?;
        self.activator.set(false);
        self.cleaned.set(true);
        Ok(())
    }
}

struct Opened {
    window: AnyWindowHandle,
    probe: Entity<Probe>,
    system: Rc<TestSystem>,
    events: UnboundedSender<Heard>,
}

impl Opened {
    async fn new(cx: &mut TestAppContext) -> Self {
        let system = Rc::new(TestSystem::default());
        let (events, heard) = unbounded_channel();
        let shown = system.clone();
        let opened = cx.update(|cx| {
            begin(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window.activate_window();
                cx.new(|cx| Probe::new(shown, heard, window, cx))
            })
        });
        let (window, probe) = opened.await.unwrap();
        cx.simulate_window_resize(window, SIZE);
        Self {
            window,
            probe,
            system,
            events,
        }
    }

    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        let click = |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            window.click(id, cx);
        };
        cx.update_window(self.window, |_, window, cx| click(window, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn wait(&self, seconds: u64, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_secs(seconds));
        cx.run_until_parked();
    }

    fn journal(&self, cx: &TestAppContext) -> String {
        self.probe
            .read_with(cx, |probe, _| probe.journal.newest_first())
    }

    fn says(&self, text: &str, cx: &TestAppContext) {
        let journal = self.journal(cx);
        assert!(journal.contains(text), "{text}\n\n{journal}");
    }
}

#[test]
fn only_the_flag_opens_the_probe() {
    for (arguments, expected) in [
        (&["mRemoteX.exe"][..], false),
        (&["--probe-alerts"], false),
        (&["mRemoteX.exe", "--load-test"], false),
        (&["mRemoteX.exe", "--load-test", "--probe-alerts"], true),
    ] {
        let arguments = arguments.iter().map(OsString::from);
        assert_eq!(is_wanted(arguments), expected);
    }
}

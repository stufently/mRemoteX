//! The setting, the taskbar and the end of the program.

use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, READ, WORKS, at, away, claude};
use super::listed::listed;
use super::*;
use crate::alerts::{Outcome, Permission};
use crate::settings;

impl Fixture {
    fn switch_alerts(&self, on: bool, cx: &mut TestAppContext) {
        self.window(cx, |_, cx| {
            settings::change(cx, |settings| settings.notifications = on);
        });
    }
}

#[gpui_kit::test]
async fn the_setting_stops_the_alerts_but_not_the_number(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&at(0, &[]), cx).await;
    let system = fixture.system.clone();
    fixture.switch_alerts(false, cx);
    let asked = system.asked.get();
    fixture.leave_window(cx);
    fixture.window(cx, |window, _| window.activate_window());
    fixture.leave_window(cx);
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    fixture.wait(LONG, cx);
    assert!(alerts(cx).is_empty());
    assert_eq!(system.flashes.get(), 0);
    assert_eq!(*system.numbers.borrow(), [1]);
    assert_eq!((system.prepared.get(), system.asked.get()), (0, asked));

    fixture.switch_alerts(true, cx);
    assert!(system.asked.get() > asked);
    fixture.wait(READ, cx);
    assert_eq!(there(cx).len(), 1);
    fixture.switch_alerts(false, cx);
    assert!(there(cx).is_empty());
}

/// It comes when the Explorer starts again.
#[gpui_kit::test]
async fn a_new_taskbar_button_gets_the_number(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = away(&at(0, &[]), cx).await;
    let system = fixture.system.clone();
    system.new_button.send(()).unwrap();
    cx.run_until_parked();
    assert!(system.numbers.borrow().is_empty(), "there is none");
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    system.new_button.send(()).unwrap();
    cx.run_until_parked();
    assert_eq!(*system.numbers.borrow(), [1, 1]);
}

/// Nothing else says why the number is not on the button.
#[gpui_kit::test]
async fn the_report_says_what_became_of_the_number(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&at(0, &[]), cx).await;
    let taskbar = |cx: &mut TestAppContext| {
        let report = fixture.report(cx);
        let mut lines = report.lines();
        let line = lines.find_map(|line| line.strip_prefix("Taskbar number: "));
        line.expect("no line").to_owned()
    };
    let nothing = "waiting agents 0; never set; calls 0; new buttons 0";
    assert_eq!(taskbar(cx), nothing);
    let system = fixture.system.clone();
    system.outcome.set(Outcome::Failed(-1));
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    system.new_button.send(()).unwrap();
    cx.run_until_parked();
    let failed = "waiting agents 1; last set to 1, error 0xFFFFFFFF; calls 2; new buttons 1";
    assert_eq!(taskbar(cx), failed);
}

/// A click on one that stays would lead nowhere.
#[gpui_kit::test]
async fn the_alerts_end_with_the_program(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = away(&at(0, &[]), cx).await;
    let system = fixture.system.clone();
    assert_eq!(system.cleared.get(), 1, "those of a run before");
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!((alerts(cx).len(), system.cleared.get()), (1, 1));
    cx.quit();
    assert_eq!(system.cleared.get(), 2);
}

/// Windows needs its file before the alert, and an agent that has finished calls at once. Without
/// an agent nothing is written to the computer.
#[gpui_kit::test]
async fn the_icon_is_there_before_the_first_alert(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&at(0, &[]), cx).await;
    let system = fixture.system.clone();
    fixture.wait(LONG, cx);
    assert_eq!(system.prepared.get(), 0);
    wire.find(&at(13, &[claude(WORKS, 12)]), cx);
    assert_eq!(system.prepared.get(), 1);
    fixture.next_poll(&wire, &at(16, &[claude(ASKS_NOW, 15)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!((alerts(cx).len(), system.prepared.get()), (1, 1));
}

/// Windows shows nothing without a word, so the program has to say it.
#[gpui_kit::test]
async fn the_answer_of_windows_is_in_the_report_and_the_settings(cx: &mut TestAppContext) {
    const REFUSED: &str = "they are off for mRemoteX";
    let (fixture, _, _server, wire) = away(&at(0, &[]), cx).await;
    let line = |cx: &mut TestAppContext| {
        let report = fixture.report(cx);
        let mut lines = report.lines();
        let line = lines.find_map(|line| line.strip_prefix("Notifications: "));
        line.expect("no line").to_owned()
    };
    let nothing = "asked Windows to show 0; clicks 0; Windows says enabled";
    assert_eq!(line(cx), nothing);
    fixture.system.permission.set(Permission::OffForProgram);
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    fixture.wait(LONG, cx);
    fixture.click_alert(&there(cx)[0], cx);
    let refused = "asked Windows to show 1; clicks 1; Windows says disabled for this program";
    assert_eq!(line(cx), refused);
    fixture.click("settings", cx);
    assert!(fixture.is_told(REFUSED, cx));
    // Somebody turns them on in Windows and comes back.
    fixture.leave_window(cx);
    fixture.system.permission.set(Permission::Given);
    fixture.window(cx, |window, _| window.activate_window());
    cx.run_until_parked();
    assert!(!fixture.is_told(REFUSED, cx));
}

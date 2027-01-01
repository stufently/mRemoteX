//! The setting, the taskbar and the end of the program.

use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, WORKS, at, away, claude};
use super::listed::listed;
use super::*;
use crate::alerts::Outcome;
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
    let (fixture, _, _server, wire) = listed(&at(0, &[claude(WORKS, 0)]), cx).await;
    let system = fixture.system.clone();
    fixture.switch_alerts(false, cx);
    fixture.leave_window(cx);
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    fixture.wait(LONG, cx);
    assert!(alerts(cx).is_empty());
    assert_eq!(system.flashes.get(), 0);
    assert_eq!(*system.numbers.borrow(), [1]);
    assert_eq!(system.prepared.get(), 0);

    fixture.switch_alerts(true, cx);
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

/// Windows needs its file before the alert, and whoever leaves the window late is called at once.
/// Without an agent that waits nothing is written to the computer.
#[gpui_kit::test]
async fn the_icon_is_there_before_the_first_alert(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&at(0, &[claude(WORKS, 0)]), cx).await;
    let system = fixture.system.clone();
    fixture.wait(LONG, cx);
    assert_eq!(system.prepared.get(), 0);
    fixture.next_poll(&wire, &at(13, &[claude(ASKS_NOW, 12)]), cx);
    assert_eq!(system.prepared.get(), 1, "somebody is still there");
    fixture.wait(LONG, cx);
    assert!(alerts(cx).is_empty());
    fixture.leave_window(cx);
    assert_eq!(alerts(cx).len(), 1);

    // Another question.
    wire.find(&at(23, &[claude(WORKS, 22)]), cx);
    fixture.next_poll(&wire, &at(26, &[claude(ASKS_NOW, 25)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!((alerts(cx).len(), system.prepared.get()), (2, 1));
}

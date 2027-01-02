//! A server that wants the password on the clipboard, or whose agent repeats it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gpui_kit::VisualTestContext;

use super::super::clipboard::sequence;
use super::super::*;
use super::window::texts;
use super::{SECRET, tell};
use crate::clipboard::tests::{HeldClipboard, wait};
use crate::terminal_view::REPORT_PAUSE;

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    let clipboard = HeldClipboard::install(cx);
    fixture.click_tab(0, cx);
    what_a_program_says(fixture, cx);
    what_an_agent_says(fixture, cx);
    what_an_agent_shows(fixture, cx);
    fixture.copies(0, SECRET, cx);
    let shown = texts("server copies", fixture, cx);
    assert!(shown.contains("web-01 wants to copy text"));
    fixture.choose("clipboard-allow", cx);
    wait(1500, cx);
    assert_eq!(fixture.notices(cx), 1);
    texts("server copies", fixture, cx);
    fixture.window(cx, |window, cx| window.clear_notifications(cx));

    clipboard.held.set(false);
    fixture.copies(0, SECRET, cx);
    assert!(clipboard.copied.take() == [SECRET]);
    // Broken in the middle, and above the limit.
    let cut = sequence(SECRET).replace("==", "=");
    for output in [cut, sequence(&SECRET.repeat(100_000))] {
        fixture.update(cx, |main, _, _| {
            main.tabs.active_tab().unwrap().show(&output)
        });
        fixture.copies(0, "", cx);
        texts("server copies", fixture, cx);
    }
    assert!(clipboard.copied.borrow().is_empty());
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
    fixture.click("copy-report", cx);
    let report = clipboard.copied.take().concat();
    assert!(!report.is_empty());
    tell("server copies", report);
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
}

/// A message of a program is meant for the notification, and it goes nowhere else.
fn what_a_program_says(fixture: &Fixture, cx: &mut TestAppContext) {
    VisualTestContext::from_window(fixture.window, cx).deactivate_window();
    let message = format!("\x1b]777;notify;Build;{SECRET}\x07");
    fixture.writes(0, &message, cx);
    let alerts = cx.shown_system_notifications();
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].body.contains(SECRET));
    texts("server copies", fixture, cx);
    fixture.window(cx, |window, _| window.activate_window());
    // The window looks at the next report only then.
    fixture.wait(REPORT_PAUSE, cx);
}

/// The message of an agent can have the text of a command.
fn what_an_agent_says(fixture: &Fixture, cx: &mut TestAppContext) {
    let message = STANDARD.encode(SECRET);
    let report = format!("\x1b]7501;state=blocked:app=codex:msg={message}\x07");
    fixture.update(cx, |main, _, _| {
        main.tabs.active_tab().unwrap().show(&report)
    });
    cx.run_until_parked();
    let agent = fixture.main.read_with(cx, |main, _| {
        let agent = main.tabs.active_tab().unwrap().agent().cloned();
        agent.expect("the report has come")
    });
    assert!(agent.1.message.as_deref() == Some(SECRET));
    tell("server copies", format!("{agent:?}"));
    texts("server copies", fixture, cx);
    VisualTestContext::from_window(fixture.window, cx).deactivate_window();
    fixture.wait(Duration::from_secs(6), cx);
    // Without the message of the program, which has the secret.
    let alerts = cx.shown_system_notifications().split_off(1);
    let titles: Vec<_> = alerts.iter().map(|alert| alert.title.as_str()).collect();
    tell("alerts", format!("{titles:?}"));
    // The text of the alert has it, and nothing else.
    let mut codex = alerts.iter();
    assert!(
        codex.any(|alert| alert.title.starts_with("Codex is waiting: ") && alert.body == SECRET)
    );
    fixture.window(cx, |window, _| window.activate_window());
    cx.run_until_parked();
}

/// The command that it asks about is read from its screen.
fn what_an_agent_shows(fixture: &Fixture, cx: &mut TestAppContext) {
    let sample = "../mrx-agent/tests/screen/samples/codex-0.180.0-bash-70.txt";
    let screen = std::fs::read_to_string(sample).unwrap();
    let screen = screen.replace("$ touch /tmp/made", &format!("$ {SECRET}"));
    let screen = screen.replace('\n', "\r\n");
    let report = |state| format!("\x1b]7501;state={state}:app=codex\x07");
    VisualTestContext::from_window(fixture.window, cx).deactivate_window();
    fixture.writes(0, &report("working"), cx);
    fixture.wait(REPORT_PAUSE, cx);
    fixture.writes(
        0,
        &format!("\x1b[2J\x1b[H{screen}{}", report("blocked")),
        cx,
    );
    fixture.wait(Duration::from_secs(6), cx);
    let alert = cx.shown_system_notifications().pop().unwrap();
    let expected = format!("Would you like to run the following command?\n{SECRET}");
    assert!(alert.body == expected, "another text");
    texts("server copies", fixture, cx);
    fixture.writes(0, "\x1b[2J\x1b[H", cx);
    fixture.window(cx, |window, _| window.activate_window());
    fixture.wait(REPORT_PAUSE, cx);
}

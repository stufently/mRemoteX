//! A server that wants the password on the clipboard, or whose agent repeats it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gpui_kit::VisualTestContext;

use super::super::clipboard::sequence;
use super::super::*;
use super::window::texts;
use super::{SECRET, tell};
use crate::clipboard::tests::{HeldClipboard, wait};

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    let clipboard = HeldClipboard::install(cx);
    fixture.click_tab(0, cx);
    what_an_agent_says(fixture, cx);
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
    let alerts = cx.shown_system_notifications();
    assert_eq!(alerts.len(), 1);
    tell("alerts", format!("{alerts:?}"));
    fixture.window(cx, |window, _| window.activate_window());
    cx.run_until_parked();
}

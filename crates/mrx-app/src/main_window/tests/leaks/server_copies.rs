//! A server that wants the password on the clipboard.

use super::super::clipboard::sequence;
use super::super::*;
use super::window::texts;
use super::{SECRET, tell};
use crate::clipboard::tests::{HeldClipboard, wait};

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    let clipboard = HeldClipboard::install(cx);
    fixture.click_tab(0, cx);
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

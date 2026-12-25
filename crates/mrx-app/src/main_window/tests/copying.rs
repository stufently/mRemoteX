//! "Copy report" while another program has the clipboard.

use super::*;
use crate::clipboard::tests::{HeldClipboard, notices, wait};

#[gpui_kit::test]
async fn the_report_is_announced_once_it_is_copied(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let clipboard = HeldClipboard::install(cx);
    fixture.click("copy-report", cx);
    wait(80, cx);
    assert_eq!(notices(fixture.window, cx), 0, "it is not there yet");
    clipboard.held.set(false);
    wait(100, cx);
    let copied = clipboard.copied.borrow().concat();
    assert!(copied.contains(strings::report::VERSION), "{copied}");
    assert_eq!(notices(fixture.window, cx), 1);
}

#[gpui_kit::test]
async fn a_report_that_was_not_copied_is_not_announced(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let clipboard = HeldClipboard::install(cx);
    fixture.click("copy-report", cx);
    wait(900, cx);
    assert_eq!(notices(fixture.window, cx), 0);
    wait(300, cx);
    assert_eq!(notices(fixture.window, cx), 1, "only the error");
    clipboard.held.set(false);
    wait(1000, cx);
    assert!(clipboard.copied.borrow().is_empty());
}

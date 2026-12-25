//! Copying while another program has the clipboard.

use super::*;
use crate::clipboard::tests::{HeldClipboard, notices, wait};

#[gpui_kit::test]
async fn a_selection_is_copied_when_the_clipboard_is_free(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    let clipboard = HeldClipboard::install(cx);
    fixture.drag((0.2, 0.5), (4.8, 0.5), cx);
    wait(80, cx);
    // What was selected at the release counts.
    fixture.press(&["enter"], cx);
    clipboard.held.set(false);
    wait(100, cx);
    assert_eq!(*clipboard.copied.borrow(), ["hello"]);
    assert_eq!(notices(fixture.window, cx), 0);
}

#[gpui_kit::test]
async fn copy_keys_wait_for_the_clipboard_too(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    let clipboard = HeldClipboard::install(cx);
    fixture.drag((0.2, 0.5), (4.8, 0.5), cx);
    wait(500, cx);
    fixture.press(&["ctrl-shift-c"], cx);
    wait(800, cx);
    assert_eq!(notices(fixture.window, cx), 0, "the time starts again");
    clipboard.held.set(false);
    wait(100, cx);
    assert_eq!(*clipboard.copied.borrow(), ["hello"]);
}

#[gpui_kit::test]
async fn a_selection_that_was_not_copied_is_reported(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    let _held = HeldClipboard::install(cx);
    fixture.drag((0.2, 0.5), (4.8, 0.5), cx);
    wait(1200, cx);
    assert_eq!(notices(fixture.window, cx), 1);
    assert_eq!(copied(cx), OLD);
}

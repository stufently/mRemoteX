//! Copying a saved password.

use mrx_core::NodeId;

use super::*;
use crate::password_clipboard::CopyError;
use crate::password_clipboard::tests::FakeClipboard;
use crate::workspace::copying::CLEAR_AFTER;

const PASSWORD: &str = "correct horse";

async fn with_password(cx: &mut TestAppContext) -> (Fixture, FakeClipboard, NodeId) {
    let clipboard = FakeClipboard::install(cx);
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let folder = fixture.folder(None, "Prod", cx);
    fixture.save_password(folder, PASSWORD, cx);
    fixture.server(Some(folder), "web-01", cx);
    fixture.double_click_row("Prod", cx);
    (fixture, clipboard, folder)
}

fn after(time: Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn copying_asks_and_names_the_server(cx: &mut TestAppContext) {
    let (fixture, clipboard, folder) = with_password(cx).await;
    clipboard.set("before");
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    let texts = fixture.texts(cx);
    for part in [
        "Copy the password of \"web-01\"?",
        "Other programs can read the clipboard. It is cleared after 30 seconds.",
        "The password comes from the folder \"Prod\".",
    ] {
        assert!(texts.contains(part), "{part}: {texts}");
    }
    fixture.click("copy-agree", cx);
    assert_eq!(clipboard.text().as_deref(), Some("before"), "too fast");
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(clipboard.text().as_deref(), Some("before"));

    fixture.select("Prod", cx);
    fixture.click("prop-password-copy", cx);
    let texts = fixture.texts(cx);
    assert!(!texts.contains("comes from the folder"), "{texts}");
    fixture.choose("copy-agree", cx);
    assert_eq!(clipboard.text().as_deref(), Some(PASSWORD));

    fixture.set(folder, cx, |own| own.password = None);
    fixture.choose_in_menu("web-01", strings::RENAME, cx);
    fixture.press("escape", cx);
    fixture.row_at("web-01", 0.5, cx);
    assert!(!fixture.has("prop-password-copy", cx));
}

#[gpui_kit::test]
async fn copied_password_is_cleared_once(cx: &mut TestAppContext) {
    let (fixture, clipboard, _) = with_password(cx).await;
    let copy = |cx: &mut TestAppContext| {
        fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
        fixture.choose("copy-agree", cx);
        assert_eq!(clipboard.text().as_deref(), Some(PASSWORD));
    };
    copy(cx);
    after(CLEAR_AFTER - Duration::from_millis(1), cx);
    assert!(clipboard.text().is_some());
    after(Duration::from_millis(1), cx);
    assert_eq!(clipboard.text(), None);
    assert_eq!(clipboard.cleared(), 1);
    after(CLEAR_AFTER * 2, cx);
    assert_eq!(clipboard.cleared(), 1);

    // Somebody has copied something else.
    copy(cx);
    clipboard.set("mine");
    after(CLEAR_AFTER, cx);
    assert_eq!(clipboard.text().as_deref(), Some("mine"));

    // The end of the program does not wait for the time.
    copy(cx);
    assert!(!fixture.close(cx), "the tests cannot save passwords");
    assert_eq!(clipboard.text().as_deref(), Some(PASSWORD));
    let start = Instant::now();
    while !fixture.has("close-anyway", cx) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "nobody was asked"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    fixture.choose("close-anyway", cx);
    assert!(fixture.is_gone(cx));
    assert_eq!(clipboard.text(), None);
}

#[gpui_kit::test]
async fn the_end_of_the_program_leaves_other_text(cx: &mut TestAppContext) {
    let (fixture, clipboard, _) = with_password(cx).await;
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    fixture.choose("copy-agree", cx);
    clipboard.set("mine");
    fixture.update(cx, |main, window, cx| main.leave(window, cx));
    assert!(fixture.is_gone(cx));
    assert_eq!(clipboard.text().as_deref(), Some("mine"));
}

#[gpui_kit::test]
async fn a_password_that_cannot_be_cleared_at_the_end_is_told(cx: &mut TestAppContext) {
    let (fixture, clipboard, _) = with_password(cx).await;
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    fixture.choose("copy-agree", cx);
    clipboard.set_busy(true);
    fixture.update(cx, |main, window, cx| main.leave(window, cx));
    assert!(fixture.is_gone(cx));
    assert!(cx.update(|cx| cx.has_global::<crate::workspace::LeftBehind>()));
}

#[gpui_kit::test]
async fn new_copy_restarts_the_time(cx: &mut TestAppContext) {
    let (fixture, clipboard, _) = with_password(cx).await;
    for _ in 0..2 {
        fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
        fixture.choose("copy-agree", cx);
        after(CLEAR_AFTER - Duration::from_secs(1), cx);
        assert_eq!(clipboard.text().as_deref(), Some(PASSWORD));
    }
    after(Duration::from_secs(1), cx);
    assert_eq!(clipboard.text(), None);
}

#[gpui_kit::test]
async fn a_busy_clipboard_is_tried_again(cx: &mut TestAppContext) {
    let (fixture, clipboard, _) = with_password(cx).await;
    clipboard.set_busy(true);
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    fixture.choose("copy-agree", cx);
    crate::clipboard::tests::wait(100, cx);
    clipboard.set_busy(false);
    crate::clipboard::tests::wait(100, cx);
    assert_eq!(clipboard.text().as_deref(), Some(PASSWORD));

    clipboard.set_busy(true);
    after(CLEAR_AFTER, cx);
    crate::clipboard::tests::wait(1500, cx);
    assert_eq!(fixture.notices(cx), 1);
    // It goes on, more slowly.
    clipboard.set_busy(false);
    after(Duration::from_secs(1), cx);
    assert_eq!(clipboard.text(), None);

    // Something newer came while the copy was waiting.
    clipboard.set_busy(true);
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    fixture.choose("copy-agree", cx);
    clipboard.set("newer");
    clipboard.set_busy(false);
    crate::clipboard::tests::wait(100, cx);
    assert_eq!(clipboard.text().as_deref(), Some("newer"));
    assert_eq!(fixture.notices(cx), 2);
}

/// Another program copies something after the last look at the clipboard.
#[gpui_kit::test]
async fn a_newer_text_stays_on_the_clipboard(cx: &mut TestAppContext) {
    let (fixture, clipboard, folder) = with_password(cx).await;
    let workspace = fixture.workspace(cx).unwrap();
    let state = workspace.read_with(cx, |workspace, _| workspace.clipboard_state());
    clipboard.set("newer");
    let copied = workspace.update(cx, |workspace, cx| {
        workspace.copy_password(folder, state, cx)
    });
    assert_eq!(copied, Err(CopyError::Changed));
    assert_eq!(clipboard.text().as_deref(), Some("newer"));
}

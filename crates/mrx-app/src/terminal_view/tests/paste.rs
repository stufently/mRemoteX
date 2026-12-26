use gpui_kit::test::TestWindowExt;
use gpui_kit::{ClipboardItem, MouseButton, TestAppContext};

use super::Fixture;

#[gpui_kit::test]
async fn paste_of_several_lines_asks_first(cx: &mut TestAppContext) {
    for paste in ["ctrl-shift-v", "shift-insert"] {
        pastes_and_asks_first(paste, cx).await;
    }
}

async fn pastes_and_asks_first(paste: &str, cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let clipboard = |text: &str, cx: &mut TestAppContext| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
    };
    let asks = |cx: &mut TestAppContext| {
        fixture.update(cx, |_, window, cx| {
            use gpui_kit::component::WindowExt as _;
            window.has_active_dialog(cx)
        })
    };
    clipboard("one line", cx);
    assert_eq!(fixture.press(&[paste], cx), "one line");
    assert!(!asks(cx));

    clipboard("rm a\nrm b\n", cx);
    for key in ["enter", "space", "escape"] {
        assert_eq!(fixture.press(&[paste], cx), "");
        assert!(asks(cx), "{key}");
        assert_eq!(fixture.press(&[key], cx), "", "{key}");
        assert!(!asks(cx), "{key}");
        // The terminal has the focus again.
        assert_eq!(fixture.press(&["ctrl-c"], cx), "\x03", "{key}");
    }

    // "Cancel" has the focus, and "Paste" is the next button.
    let keys = [paste, "tab", "space"];
    assert_eq!(fixture.press(&keys, cx), "rm a\rrm b\r");
    assert!(!asks(cx));

    fixture.press(&[paste], cx);
    fixture.update(cx, |_, window, cx| window.render_frame(cx));
    fixture.update(cx, |_, window, cx| window.click("paste-confirm", cx));
    assert_eq!(fixture.remote.take(), "rm a\rrm b\r");
    assert!(!asks(cx));

    fixture.output("\x1b[?2004h");
    fixture.frame(cx);
    let pasted = "\x1b[200~rm a\rrm b\r\x1b[201~";
    assert_eq!(fixture.press(&[paste], cx), pasted);
    fixture.click(MouseButton::Right, cx);
    assert_eq!(fixture.remote.take(), pasted);
}

#[gpui_kit::test]
async fn a_right_click_pastes_only_if_wanted(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    cx.write_to_clipboard(ClipboardItem::new_string("one line".into()));
    for wanted in [false, true] {
        fixture.update(cx, |_, _, cx| {
            crate::settings::init(cx);
            crate::settings::change(cx, |settings| settings.right_click_pastes = wanted);
        });
        fixture.click(MouseButton::Right, cx);
        assert_eq!(fixture.remote.take() == "one line", wanted);
        assert_eq!(fixture.press(&["shift-insert"], cx), "one line");
    }
}

/// Copies two lines and gives what the program gets if it takes pastes as a whole.
fn copy_two_lines(cx: &mut TestAppContext) -> &'static str {
    cx.write_to_clipboard(ClipboardItem::new_string("rm a\nrm b\n".into()));
    "\x1b[200~rm a\rrm b\r\x1b[201~"
}

#[gpui_kit::test]
async fn paste_asks_by_the_current_mode_and_not_by_the_drawn_one(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let whole = copy_two_lines(cx);
    // No frame is drawn between the output and the keys.
    fixture.output("\x1b[?2004h");
    assert_eq!(fixture.press(&["ctrl-shift-v"], cx), whole);
    fixture.frame(cx);
    fixture.output("\x1b[?2004l");
    assert_eq!(fixture.press(&["ctrl-shift-v"], cx), "", "a shell runs it");
    assert_eq!(fixture.press(&["tab", "space"], cx), "rm a\rrm b\r");
}

#[gpui_kit::test]
async fn confirmed_paste_uses_the_mode_of_that_moment(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let whole = copy_two_lines(cx);
    assert_eq!(fixture.press(&["ctrl-shift-v"], cx), "");
    fixture.output("\x1b[?2004h");
    assert_eq!(fixture.press(&["tab", "space"], cx), whole);
}

#[gpui_kit::test]
async fn huge_paste_is_confirmed_even_with_bracketed_paste(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;

    const MB: usize = 1024 * 1024;
    let fixture = Fixture::new(cx).await;
    fixture.output("\x1b[?2004h");
    // The size counts and not the lines: there are none.
    for (size, asks, pasted) in [
        (MB, false, true),
        (MB + 1, true, true),
        (16 * MB, true, true),
        (16 * MB + 1, true, false),
    ] {
        cx.write_to_clipboard(ClipboardItem::new_string("x".repeat(size)));
        let brackets = "\x1b[200~\x1b[201~".len();
        let sent = fixture.press(&["ctrl-shift-v"], cx);
        assert_eq!(sent.len(), if asks { 0 } else { size + brackets }, "{size}");
        let dialog = |cx: &mut TestAppContext| {
            fixture.update(cx, |_, window, cx| window.has_active_dialog(cx))
        };
        assert_eq!(dialog(cx), asks, "{size}");
        if asks {
            // The first button only closes the dialog. There may be no other one.
            let sent = fixture.press(&["tab", "space"], cx);
            let expected = if pasted { size + brackets } else { 0 };
            assert_eq!(sent.len(), expected, "{size}");
        }
        assert!(!dialog(cx), "{size}");
    }
}

/// The first question was only about the size.
#[gpui_kit::test]
async fn a_paste_that_would_run_now_is_asked_about_again(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;

    let fixture = Fixture::new(cx).await;
    let dialog =
        |cx: &mut TestAppContext| fixture.update(cx, |_, window, cx| window.has_active_dialog(cx));
    let lines = "rm a\n".repeat(300_000);
    cx.write_to_clipboard(ClipboardItem::new_string(lines.clone()));
    for (last_keys, size) in [(&["enter"][..], 0), (&["tab", "space"], lines.len())] {
        fixture.output("\x1b[?2004h");
        assert_eq!(fixture.press(&["ctrl-shift-v"], cx).len(), 0);
        fixture.output("\x1b[?2004l");
        assert_eq!(fixture.press(&["tab", "space"], cx).len(), 0);
        assert!(dialog(cx), "a shell would run it");
        // One more change is not one more question: the warning was there.
        fixture.output("\x1b[?2004h\x1b[?2004l");
        assert_eq!(fixture.press(last_keys, cx).len(), size);
        assert!(!dialog(cx));
    }
}

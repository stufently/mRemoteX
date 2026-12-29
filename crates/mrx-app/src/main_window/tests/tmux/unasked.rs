//! Windows that come by themselves, and the keys that were meant for what is behind them.

use gpui_kit::test::{TestEventExt as _, TestInput};
use gpui_kit::{Bounds, ElementInputHandler};

use super::windows::{UNASKED, before};
use super::*;
use crate::double_click::let_time_pass;

/// Windows waits for half a second or more before a key that is held comes again.
#[gpui_kit::test]
async fn a_key_held_since_before_the_window_says_nothing(cx: &mut TestAppContext) {
    for (what, _) in UNASKED {
        for key in ["escape", "enter", "space"] {
            let window = before(what, cx).await;
            let fixture = &window.fixture;
            fixture.window(cx, |window, cx| window.key_down(key, false, cx));
            window.show(cx);
            let_time_pass();
            for _ in 0..3 {
                fixture.window(cx, |window, cx| window.key_down(key, true, cx));
            }
            fixture.window(cx, |window, cx| window.key_up(key, cx));
            assert!(fixture.has_dialog(cx), "{what}, {key}");
            assert!(!window.agreed(cx), "{what}, {key}");
            fixture.press("escape", cx);
            assert!(!fixture.has_dialog(cx), "{what}, {key}");
            assert!(!window.agreed(cx), "{what}, {key}");
        }
    }
}

/// An input method gives text without a key.
#[gpui_kit::test]
async fn text_from_before_the_window_is_not_kept(cx: &mut TestAppContext) {
    let window = before("the login", cx).await;
    let fixture = &window.fixture;
    window.show(cx);
    for (text, expected) in [("rm -r", ""), ("x", "x")] {
        fixture.window(cx, |window, cx| {
            let focused = window.focused_input(cx).expect("no field");
            let field = focused.as_input().expect("another field").clone();
            let handler = ElementInputHandler::new(Bounds::default(), field);
            TestInput::new(handler, window).commit_text(text, cx);
        });
        assert_eq!(fixture.value_of("login-answer", cx), expected);
        let_time_pass();
    }
}

/// The user has asked for this one, so "no" is quick, and only "yes" needs a press of its own.
#[gpui_kit::test]
async fn a_deletion_needs_a_new_press(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "web-01", cx);
    for key in ["enter", "space"] {
        fixture.select("web-01", cx);
        fixture.press("delete", cx);
        fixture.press("tab", cx);
        fixture.window(cx, |window, cx| window.key_down(key, false, cx));
        let_time_pass();
        fixture.window(cx, |window, cx| window.key_up(key, cx));
        assert!(
            fixture.has_dialog(cx) && fixture.has_row("web-01", cx),
            "{key}"
        );
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx), "{key}");
    }
    fixture.press("delete", cx);
    let_time_pass();
    fixture.press("tab", cx);
    fixture.press("enter", cx);
    assert!(!fixture.has_row("web-01", cx));
}

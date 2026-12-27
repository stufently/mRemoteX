//! A click next to a window with fields is often a miss. It must not lose what was typed.

use gpui_kit::{MouseButton, point};

use super::*;

#[gpui_kit::test]
async fn a_click_outside_keeps_what_was_typed(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for (button, field, text) in [
        ("add-server", "new-host", "web-01.example"),
        // It counts only if it is a number that is possible.
        ("settings", "scrollback", "99"),
    ] {
        for leave in ["escape", "close"] {
            fixture.click(button, cx);
            fixture.replace_text(field, text, cx);
            fixture.click_at(point(px(20.), px(780.)), MouseButton::Left, cx);
            assert!(fixture.has_dialog(cx), "{button}");
            assert_eq!(fixture.value_of(field, cx), text);
            match leave {
                "close" => fixture.click("close", cx),
                key => fixture.press(key, cx),
            }
            assert!(!fixture.has_dialog(cx), "{button}: {leave}");
        }
    }
    assert!(fixture.rows(cx).is_empty());
}

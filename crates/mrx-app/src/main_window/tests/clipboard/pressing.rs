//! The question comes under a pointer or a key that was meant for something else.

use gpui_kit::test::TestEventExt as _;
use gpui_kit::{MouseButton, VisualTestContext};

use super::*;
use crate::double_click::{let_pass, let_time_pass};

#[gpui_kit::test]
async fn an_early_press_of_the_mouse_is_no_answer(cx: &mut TestAppContext) {
    for button in [ALLOW, NOT_NOW, NEVER] {
        let Stand {
            fixture,
            clipboard,
            id,
            _server,
            ..
        } = stand(cx).await;
        fixture.connected(id, cx);
        fixture.click_tab(0, cx);
        fixture.copies(0, "text", cx);
        let at = fixture.window(cx, |window, _| window.find(button).bounds().center());
        // Somebody goes on clicking there.
        for _ in 0..5 {
            fixture.click_at(at, MouseButton::Left, cx);
            assert!(fixture.wants_to_copy(cx), "{button}");
            let_pass(Duration::from_millis(150));
        }
        // Pressed early, and slow to come up.
        fixture.window(cx, |window, cx| {
            window.pointer_down(at, MouseButton::Left, cx);
        });
        let_time_pass();
        fixture.window(cx, |window, cx| {
            window.pointer_up(at, MouseButton::Left, cx)
        });
        assert!(fixture.wants_to_copy(cx), "{button}");
        // It comes to the screen again.
        fixture.click_tab(1, cx);
        fixture.click_tab(0, cx);
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(fixture.wants_to_copy(cx), "{button}");
        // The click that brings the window back can be on the button.
        let_time_pass();
        VisualTestContext::from_window(fixture.window, cx).deactivate_window();
        // Windows can bring it before it says that the window is back.
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(fixture.wants_to_copy(cx), "{button}: too early");
        fixture.window(cx, |window, _| window.activate_window());
        cx.run_until_parked();
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(fixture.wants_to_copy(cx), "{button}");
        assert!(copied(&clipboard).is_empty(), "{button}");
        // More text does not begin the time anew.
        let_time_pass();
        fixture.copies(0, "more", cx);
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(!fixture.wants_to_copy(cx), "{button}");
    }
}

/// What is on the screen can be older than the return.
#[gpui_kit::test]
async fn the_old_drawing_waits_again_too(cx: &mut TestAppContext) {
    let Stand {
        fixture, _server, ..
    } = stand(cx).await;
    fixture.copies(0, "text", cx);
    let drawn = fixture.update(cx, |main, _, _| {
        let tab = main.tabs.active_tab().unwrap();
        tab.from_server.typing().unwrap().clone()
    });
    // The test window draws by itself before each press, so look at what the old drawing has.
    let_time_pass();
    VisualTestContext::from_window(fixture.window, cx).deactivate_window();
    assert!(!drawn.is_too_fresh());
    fixture.window(cx, |window, _| window.activate_window());
    assert!(drawn.is_too_fresh());
}

/// Somebody can go to the button with the keyboard, but not with a key that is still held.
#[gpui_kit::test]
async fn only_a_new_press_of_a_key_is_an_answer(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let Stand {
            fixture,
            clipboard,
            line,
            _server,
            ..
        } = stand(cx).await;
        fixture.window(cx, |window, cx| window.key_down(key, false, cx));
        fixture.copies(0, "text", cx);
        // From the field above the tabs.
        fixture.click("address", cx);
        let is_there = |cx: &mut TestAppContext| {
            fixture.window(cx, |window, _| window.find(ALLOW).focused() == Some(true))
        };
        let mut steps = 0;
        while !is_there(cx) {
            fixture.press("tab", cx);
            fixture.frame(cx);
            steps += 1;
            assert!(steps < 50, "no way to the button");
        }
        let_time_pass();
        fixture.window(cx, |window, cx| {
            window.key_down(key, true, cx);
            window.key_up(key, cx);
        });
        assert!(fixture.wants_to_copy(cx), "{key}");
        assert!(copied(&clipboard).is_empty(), "{key}");
        fixture.press(key, cx);
        assert_eq!(copied(&clipboard), ["text"], "{key}");
        // The button has gone, and the terminal has the keyboard.
        line.take();
        fixture.press("a", cx);
        assert_eq!(line.take(), "a", "{key}");
    }
}

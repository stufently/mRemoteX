//! A button acts when a key or the mouse comes up, and here it counts when it went down.

use gpui_kit::test::TestEventExt as _;
use gpui_kit::{MouseButton, Pixels, Point};

use super::windows::{ASKED, Before, UNASKED, before, yes};
use super::*;
use crate::connect_form::Connect;
use crate::double_click::{let_pass, let_time_pass};
use crate::main_window::questions::QUESTION_TICK;

fn middle(window: &Before, what: &str, cx: &mut TestAppContext) -> Point<Pixels> {
    window.fixture.frame(cx);
    let find = |window: &mut Window, _: &mut App| window.find(yes(what)).bounds().center();
    window.fixture.window(cx, find)
}

fn down(fixture: &Fixture, at: Point<Pixels>, cx: &mut TestAppContext) {
    fixture.window(cx, |window, cx| {
        window.pointer_move(at, None, cx);
        window.pointer_down(at, MouseButton::Left, cx);
    });
}

fn up(fixture: &Fixture, at: Point<Pixels>, cx: &mut TestAppContext) {
    fixture.window(cx, |window, cx| {
        window.pointer_up(at, MouseButton::Left, cx)
    });
}

/// Only the key that has a new press of its own acts, whatever else is pressed.
#[gpui_kit::test]
async fn a_key_from_before_a_pause_says_nothing(cx: &mut TestAppContext) {
    for (what, tabs) in UNASKED.into_iter().chain(ASKED) {
        for (key, other) in [("enter", ""), ("space", ""), ("enter", "a")] {
            let row = format!("{what}, {key}, {other}");
            let window = before(what, cx).await;
            let fixture = &window.fixture;
            window.show(cx);
            let go = |cx: &mut TestAppContext| (0..tabs).for_each(|_| fixture.press("tab", cx));
            let is_unasked = UNASKED.contains(&(what, tabs));
            go(cx);
            fixture.window(cx, |window, cx| window.key_down(key, false, cx));
            let_time_pass();
            if !other.is_empty() {
                // Those keys were for the terminal, and these are for the window.
                if is_unasked {
                    go(cx);
                }
                fixture.press(other, cx);
                fixture.window(cx, |window, cx| window.key_down(key, true, cx));
            }
            fixture.window(cx, |window, cx| window.key_up(key, cx));
            assert!(fixture.has_dialog(cx), "{row}");
            assert!(!window.agreed(cx), "{row}");
            if is_unasked && other.is_empty() {
                go(cx);
            }
            fixture.press(key, cx);
            assert!(!fixture.has_dialog(cx), "{row}");
            assert!(window.agreed(cx), "{row}");
        }
    }
}

/// The second press of a double click, and a mouse that is slow to come up.
#[gpui_kit::test]
async fn an_early_press_of_the_mouse_says_nothing(cx: &mut TestAppContext) {
    for (what, _) in UNASKED.into_iter().chain(ASKED) {
        let window = before(what, cx).await;
        let fixture = &window.fixture;
        window.show(cx);
        let at = middle(&window, what, cx);
        for is_slow in [false, true] {
            down(fixture, at, cx);
            if is_slow {
                let_time_pass();
            }
            up(fixture, at, cx);
            assert!(fixture.has_dialog(cx), "{what}, {is_slow}");
            assert!(!window.agreed(cx), "{what}, {is_slow}");
        }
        // Both at once, as UI Automation does it.
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(!fixture.has_dialog(cx), "{what}");
        assert!(window.agreed(cx), "{what}");
    }
}

/// Somebody goes on clicking where the button has appeared.
#[gpui_kit::test]
async fn only_a_click_after_a_pause_counts(cx: &mut TestAppContext) {
    for (what, _) in UNASKED.into_iter().chain(ASKED) {
        let window = before(what, cx).await;
        let fixture = &window.fixture;
        window.show(cx);
        let at = middle(&window, what, cx);
        for click in 0..8 {
            fixture.click_at(at, MouseButton::Left, cx);
            assert!(fixture.has_dialog(cx), "{what}, {click}");
            assert!(!window.agreed(cx), "{what}, {click}");
            let_pass(Duration::from_millis(150));
        }
        let_time_pass();
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(window.agreed(cx), "{what}");
    }
}

#[gpui_kit::test]
async fn a_press_from_before_the_window_says_nothing(cx: &mut TestAppContext) {
    for (what, _) in UNASKED {
        let other = before(what, cx).await;
        other.show(cx);
        let at = middle(&other, what, cx);
        let window = before(what, cx).await;
        down(&window.fixture, at, cx);
        window.show(cx);
        let_time_pass();
        assert_eq!(middle(&window, what, cx), at, "{what}");
        up(&window.fixture, at, cx);
        assert!(window.fixture.has_dialog(cx), "{what}");
        assert!(!window.agreed(cx), "{what}");
    }
}

/// The next question about a key has its buttons at the same place.
#[gpui_kit::test]
async fn a_press_on_a_former_question_says_nothing(cx: &mut TestAppContext) {
    let window = before("the key", cx).await;
    window.show(cx);
    let_time_pass();
    let at = middle(&window, "the key", cx);
    down(&window.fixture, at, cx);
    let mut answer = window.fixture.ask("SHA256:B", cx);
    (window.leave)();
    window.fixture.wait(QUESTION_TICK, cx);
    assert!(window.fixture.texts(cx).contains("SHA256:B"));
    let_time_pass();
    up(&window.fixture, at, cx);
    assert!(answer.try_recv().is_err());
    down(&window.fixture, at, cx);
    up(&window.fixture, at, cx);
    assert_eq!(answer.try_recv(), Ok(true));
}

/// A window that is closed can still fade away.
#[gpui_kit::test]
async fn a_closed_window_takes_no_keys(cx: &mut TestAppContext) {
    for (what, no) in [
        ("the key", "key-refuse"),
        ("the consent", "ask-cancel"),
        ("the new session", "session-cancel"),
        ("the login", "login-cancel"),
        // Nobody waits for the answer any more.
        ("the key", ""),
        ("the consent", ""),
        ("the list", ""),
    ] {
        let window = before(what, cx).await;
        let fixture = &window.fixture;
        window.show(cx);
        // Until it is there as a whole: only then it takes time to fade away.
        fixture.wait(Duration::from_millis(300), cx);
        assert!(fixture.has_dialog(cx), "{what}");
        match (what, no) {
            ("the key", "") => {
                (window.leave)();
                fixture.wait(QUESTION_TICK, cx);
            }
            (_, "") => fixture.close_tab(0, cx),
            _ => fixture.click(no, cx),
        }
        assert!(!fixture.has_dialog(cx), "{what}, {no}");
        // A window that the user has asked for.
        fixture.update(cx, |main, window, cx| {
            let address = "127.0.0.1".to_owned();
            main.quick_connect(&Connect { address, count: 1 }, window, cx);
        });
        fixture.window(cx, |window, cx| window.input("admin", cx));
        let typed = fixture.value_of("quick-user", cx);
        assert_eq!(typed, "admin", "{what}, {no}");
    }
}

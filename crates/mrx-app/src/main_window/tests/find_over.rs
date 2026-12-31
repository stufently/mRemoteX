//! The field of the search lies over the terminal, and a person goes from one to the other.

use gpui_kit::{Bounds, MouseButton, Pixels};
use mrx_term::SelectionKind;

use super::find::{OPEN, showing};
use super::*;
use crate::clipboard::tests::HeldClipboard;
use crate::terminal_view::TYPING_PAUSE;

const ROWS: &str = "ab 0\r\nab 1\r\nab 2\r\nab 3\r\nab 4\r\n";

impl Fixture {
    fn select_word(&self, row: u16, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| {
            let terminal = main.tabs.active_tab().unwrap().terminal();
            let mut model = terminal.model.lock();
            model.select(0, row, false, SelectionKind::Words);
        });
    }

    fn bounds(&self, id: &'static str, cx: &mut TestAppContext) -> Bounds<Pixels> {
        self.frame(cx);
        self.window(cx, |window, _| window.find(id).bounds())
    }
}

#[gpui_kit::test]
async fn the_field_does_not_change_the_terminal(cx: &mut TestAppContext) {
    let (fixture, line) = showing(ROWS, cx).await;
    fixture.select_word(1, cx);
    fixture.settle(cx);
    let (size, resized) = (fixture.sizes(cx), line.resized.get());
    let is_same = |cx: &mut TestAppContext| {
        fixture.settle(cx);
        assert_eq!(fixture.sizes(cx), size);
        assert_eq!(line.resized.get(), resized);
    };
    fixture.press(OPEN, cx);
    is_same(cx);
    let selected = Some(((0, 1), "ab".into()));
    assert_eq!(fixture.found(cx), selected);
    // The search begins there.
    fixture.find("ab", cx);
    assert_eq!(fixture.match_at(cx), Some((0, 0)));
    fixture.find("nothing", cx);
    is_same(cx);
    fixture.press("escape", cx);
    is_same(cx);
}

#[gpui_kit::test]
async fn a_match_can_be_copied_after_the_search(cx: &mut TestAppContext) {
    let (fixture, line) = showing(ROWS, cx).await;
    let clipboard = HeldClipboard::install(cx);
    clipboard.held.set(false);
    fixture.press(OPEN, cx);
    fixture.find("b 4", cx);
    fixture.press("escape", cx);
    fixture.settle(cx);
    assert_eq!(fixture.found(cx), Some(((1, 4), "b 4".into())));
    fixture.press("ctrl-shift-c", cx);
    assert_eq!(*clipboard.copied.borrow(), ["b 4"]);
    fixture.press("x", cx);
    assert_eq!(line.take(), "x");
    assert_eq!(fixture.found(cx), None, "as every selection");
}

#[gpui_kit::test]
async fn the_mouse_over_the_field_is_not_for_the_program(cx: &mut TestAppContext) {
    let (fixture, line) = showing("text", cx).await;
    // It wants every movement.
    fixture.writes(0, "\x1b[?1003h\x1b[?1006h", cx);
    fixture.press(OPEN, cx);
    let bar = fixture.bounds("find-bar", cx);
    let beside = gpui_kit::point(bar.left() - px(30.), bar.center().y);
    let edge = gpui_kit::point(bar.left() + px(2.), bar.center().y);
    for (at, is_heard) in [(beside, true), (edge, false), (bar.center(), false)] {
        line.take();
        for button in [MouseButton::Left, MouseButton::Right] {
            fixture.click_at(at, button, cx);
        }
        assert_eq!(!line.take().is_empty(), is_heard, "{at:?}");
    }
    fixture.find("text", cx);
    fixture.click("find-older", cx);
    assert_eq!(line.take(), "");
}

#[gpui_kit::test]
async fn the_field_does_not_cover_the_match(cx: &mut TestAppContext) {
    let more = "more\r\n".repeat(200);
    let (fixture, _line) = showing(&format!("oldest\r\n{more}middle\r\n{more}"), cx).await;
    fixture.press(OPEN, cx);
    let state = fixture.bounds("session-state", cx);
    let rows = usize::from(fixture.grid(cx).rows);
    let is_at_top = |cx: &mut TestAppContext| {
        let bar = fixture.bounds("find-bar", cx);
        bar.top() < state.bottom() + px(20.)
    };
    fixture.find("middle", cx);
    let (_, row) = fixture.match_at(cx).unwrap();
    assert!((rows / 3..rows * 2 / 3).contains(&row), "{row} of {rows}");
    assert!(is_at_top(cx));
    // Nothing can be scrolled above this one.
    fixture.press(OPEN, cx);
    fixture.find("oldest", cx);
    assert_eq!(fixture.match_at(cx), Some((0, 0)));
    assert!(!is_at_top(cx));
}

/// None of them waits for the pause.
#[gpui_kit::test]
async fn a_new_text_is_searched_in_the_direction_of_the_key(cx: &mut TestAppContext) {
    let (fixture, _line) = showing(ROWS, cx).await;
    type Act = fn(&Fixture, &mut TestAppContext);
    let ways: [(&str, Act, usize); 5] = [
        ("enter", |fixture, cx| fixture.press("enter", cx), 1),
        ("f3", |fixture, cx| fixture.press("f3", cx), 1),
        (
            "shift-enter",
            |fixture, cx| fixture.press("shift-enter", cx),
            3,
        ),
        ("shift-f3", |fixture, cx| fixture.press("shift-f3", cx), 3),
        ("button", |fixture, cx| fixture.click("find-newer", cx), 3),
    ];
    for (name, act, row) in ways {
        fixture.press(OPEN, cx);
        fixture.select_word(2, cx);
        fixture.window(cx, |window, cx| window.input("ab", cx));
        act(&fixture, cx);
        assert_eq!(fixture.match_at(cx), Some((0, row)), "{name}");
        fixture.wait(TYPING_PAUSE, cx);
        assert_eq!(fixture.match_at(cx), Some((0, row)), "{name}: only once");
        fixture.press("escape", cx);
    }
}

/// Somebody types into the field and goes back to the terminal before the search begins.
#[gpui_kit::test]
async fn work_in_the_terminal_stops_the_pause(cx: &mut TestAppContext) {
    let (fixture, line) = showing(ROWS, cx).await;
    fixture.press(OPEN, cx);
    let state = fixture.bounds("session-state", cx);
    let at = gpui_kit::point(state.left() + px(20.), state.bottom() + px(200.));
    for key in [None, Some("x")] {
        fixture.press(OPEN, cx);
        fixture.window(cx, |window, cx| window.input("ab", cx));
        fixture.click_at(at, MouseButton::Left, cx);
        if let Some(key) = key {
            fixture.press(key, cx);
            assert_eq!(line.take(), "x");
        }
        fixture.wait(TYPING_PAUSE * 2, cx);
        assert_eq!(fixture.found(cx), None, "{key:?}");
    }
}

/// The field is empty, and the pause before that counts has not ended.
#[gpui_kit::test]
async fn the_marks_go_with_the_text_of_the_field(cx: &mut TestAppContext) {
    let (fixture, _line) = showing(ROWS, cx).await;
    let marks = |cx: &TestAppContext| {
        fixture.main.read_with(cx, |main, _| {
            let terminal = main.tabs.active_tab().unwrap().terminal();
            let lines = terminal.model.lock().screen().lines;
            lines.iter().flatten().filter(|run| run.matched).count()
        })
    };
    fixture.press(OPEN, cx);
    fixture.find("ab", cx);
    assert_eq!(marks(cx), 5);
    let state = fixture.bounds("session-state", cx);
    let at = gpui_kit::point(state.left() + px(20.), state.bottom() + px(200.));
    fixture.click_at(at, MouseButton::Left, cx);
    fixture.wait(TYPING_PAUSE, cx);
    assert_eq!(marks(cx), 5, "the field still has the text");
    fixture.press(OPEN, cx);
    fixture.press("backspace", cx);
    fixture.click_at(at, MouseButton::Left, cx);
    fixture.wait(TYPING_PAUSE, cx);
    assert_eq!(marks(cx), 0);
}

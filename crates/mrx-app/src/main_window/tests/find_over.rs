//! The field of the search lies over the terminal, and a person goes from one to the other.

use gpui_kit::{Bounds, MouseButton, Pixels};
use mrx_term::SelectionKind;

use super::find::{OPEN, showing};
use super::*;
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

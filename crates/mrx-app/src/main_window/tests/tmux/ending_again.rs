//! What goes with a session can grow while the question about its end is open.

use gpui_kit::MouseButton;
use gpui_kit::test::TestEventExt as _;

use super::ending::tmux;
use super::listed::{PAUSE, listed};
use super::*;
use crate::double_click::let_time_pass;

const END: &str = "end-agree";

impl Fixture {
    /// Opens the question about "invoices", with 3 windows and 2 others. Then tmux says this.
    fn asks_to_end(&self, wire: &Wire, then: &Tmux, cx: &mut TestAppContext) {
        self.choose_in_menu("invoices, in use", strings::END_SESSION, cx);
        self.wait(PAUSE, cx);
        wire.find(then, cx);
    }

    /// Until the first question has faded away.
    fn sees_only_the_second(&self, cx: &mut TestAppContext) {
        self.frame(cx);
        self.wait(Duration::from_millis(500), cx);
        self.frame(cx);
    }
}

fn more_windows() -> Tmux {
    Tmux {
        windows: 4,
        ..tmux()
    }
}

fn more_clients() -> Tmux {
    Tmux {
        clients: vec![(97, 7), (98, 7), (99, 7)],
        ..tmux()
    }
}

/// Whether the command has gone out.
fn is_ending(wire: &Wire) -> bool {
    let polls = wire.polls.borrow();
    polls
        .iter()
        .any(|poll| poll.script.contains("kill-session"))
}

#[gpui_kit::test]
async fn more_than_was_shown_is_asked_again(cx: &mut TestAppContext) {
    let fewer = Tmux {
        clients: vec![(99, 7)],
        windows: 2,
        ..tmux()
    };
    let gone = Tmux::new(&[(3, "billing")]);
    for (then, is_lost, new_text) in [
        (more_windows(), false, Some("has 4 windows")),
        (more_clients(), false, Some("3 other connections")),
        // What was seen before the connection was lost counts.
        (more_windows(), true, Some("has 4 windows")),
        (tmux(), false, None),
        (fewer, false, None),
        (gone, false, None),
    ] {
        let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
        fixture.asks_to_end(&wire, &then, cx);
        if is_lost {
            fixture.close_tab(0, cx);
        }
        fixture.choose(END, cx);
        if let Some(text) = new_text {
            assert!(!is_ending(&wire), "{text}");
            let shown = fixture.texts(cx);
            assert!(shown.contains(text), "{shown}");
            // Now it is known.
            fixture.sees_only_the_second(cx);
            fixture.choose(END, cx);
        }
        assert!(!fixture.has_dialog(cx), "{new_text:?}");
        assert_eq!(is_ending(&wire), !is_lost, "{new_text:?}");
    }
}

#[gpui_kit::test]
async fn the_first_answer_does_not_answer_the_second_question(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
    fixture.asks_to_end(&wire, &more_windows(), cx);
    fixture.frame(cx);
    let at = fixture.window(cx, |window, _| window.find(END).bounds().center());
    let_time_pass();
    // A double click, and one more on the new button itself.
    for _ in 0..2 {
        fixture.click_at(at, MouseButton::Left, cx);
        assert!(fixture.texts(cx).contains("has 4 windows"));
    }
    fixture.sees_only_the_second(cx);
    fixture.click(END, cx);
    assert!(fixture.has_dialog(cx) && !is_ending(&wire));
    fixture.choose("ask-cancel", cx);
    assert!(!fixture.has_dialog(cx) && !is_ending(&wire));
}

#[gpui_kit::test]
async fn a_held_key_does_not_answer_the_second_question(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
        fixture.asks_to_end(&wire, &more_windows(), cx);
        fixture.frame(cx);
        let is_there = |cx: &mut TestAppContext| {
            fixture.window(cx, |window, _| window.find(END).focused() == Some(true))
        };
        let mut steps = 0;
        while !is_there(cx) {
            fixture.press("tab", cx);
            fixture.frame(cx);
            steps += 1;
            assert!(steps < 10, "no way to the button");
        }
        let_time_pass();
        fixture.press(key, cx);
        fixture.frame(cx);
        assert!(fixture.texts(cx).contains("has 4 windows"), "{key}");
        // Neither "yes" nor "no", also not after a while.
        for _ in 0..3 {
            fixture.window(cx, |window, cx| {
                window.key_down(key, true, cx);
                window.key_up(key, cx);
            });
            assert!(fixture.has_dialog(cx) && !is_ending(&wire), "{key}");
            let_time_pass();
        }
        // The first control says "no".
        fixture.press(key, cx);
        assert!(!fixture.has_dialog(cx) && !is_ending(&wire), "{key}");
    }
}

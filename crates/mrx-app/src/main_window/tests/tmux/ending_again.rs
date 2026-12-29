//! What goes with a session can grow while the question about its end is open.

use gpui_kit::MouseButton;
use gpui_kit::test::TestEventExt as _;

use super::ending::tmux;
use super::listed::{PAUSE, listed};
use super::*;
use crate::double_click::let_time_pass;

const END: &str = "end-agree";

impl Fixture {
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

/// The answer to a poll that has begun before the consent can be older than what goes now.
#[gpui_kit::test]
async fn more_than_was_shown_is_asked_again(cx: &mut TestAppContext) {
    let fewer = Tmux {
        clients: vec![(99, 7)],
        windows: 2,
        ..tmux()
    };
    let exits = Tmux {
        exit_unattached: "on",
        ..tmux()
    };
    for (now, new_text) in [
        (more_windows(), Some("has 4 windows")),
        (more_clients(), Some("3 other connections")),
        (exits, Some("This can end all other sessions too")),
        (tmux(), None),
        (fewer, None),
    ] {
        let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
        fixture.choose_in_menu("invoices, in use", strings::END_SESSION, cx);
        fixture.wait(PAUSE, cx);
        assert_eq!(wire.polls(), 1);
        fixture.choose(END, cx);
        wire.find(&tmux(), cx);
        assert!(!is_ending(&wire), "{new_text:?}");
        wire.find(&now, cx);
        if let Some(text) = new_text {
            assert!(!is_ending(&wire), "{text}");
            let shown = fixture.texts(cx);
            assert!(shown.contains(text), "{shown}");
            // Now it is known.
            fixture.sees_only_the_second(cx);
            fixture.choose(END, cx);
            // The pause of the polls can be over.
            while !is_ending(&wire) && wire.polls() > 0 {
                wire.find(&now, cx);
            }
        }
        assert!(!fixture.has_dialog(cx), "{new_text:?}");
        assert!(is_ending(&wire), "{new_text:?}");
    }
}

/// Without a new answer nothing ends, and the user is told.
#[gpui_kit::test]
async fn without_an_answer_nothing_ends(cx: &mut TestAppContext) {
    type Step = fn(&Fixture, &Wire, &mut TestAppContext);
    let cases: [(Step, &str); 6] = [
        (
            |_, wire, cx| wire.answer_next(Err(ExecError::Timeout), cx),
            "was not ended: the server did not say",
        ),
        (
            |_, wire, cx| wire.answer_next(Err(ExecError::NoChannel), cx),
            "was not ended: no connection",
        ),
        (
            |fixture, _, cx| fixture.close_tab(0, cx),
            "was not ended: the server did not say",
        ),
        // The address of the server is another one now.
        (
            |fixture, _, cx| {
                let id = fixture.update(cx, |main, _, cx| {
                    let sessions = main.stage.sessions().unwrap().read(cx);
                    sessions.servers().next().unwrap()
                });
                fixture.set(id, cx, |own| own.user = Some("root".into()));
            },
            "was not ended: no connection",
        ),
        // It has ended without us.
        (
            |_, wire, cx| wire.find(&Tmux::new(&[(3, "billing")]), cx),
            "has ended.",
        ),
        // The user has gone on to another question.
        (
            |fixture, wire, cx| {
                fixture.choose_in_menu("billing", strings::END_SESSION, cx);
                wire.find(&more_windows(), cx);
                assert!(fixture.texts(cx).contains("End the session \"billing\"?"));
                assert!(!fixture.texts(cx).contains("has 4 windows"));
            },
            "was not ended: more would go",
        ),
    ];
    for (index, (step, text)) in cases.into_iter().enumerate() {
        let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
        fixture.choose_in_menu("invoices, in use", strings::END_SESSION, cx);
        fixture.choose(END, cx);
        step(&fixture, &wire, cx);
        assert!(!is_ending(&wire), "{index}");
        let shown = fixture.accessibility_tree(cx).replace("\\\"", "\"");
        let text = format!("The session \"invoices\" {text}");
        assert!(shown.contains(&text), "{index}: {text}");
    }
}

#[gpui_kit::test]
async fn the_first_answer_does_not_answer_the_second_question(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&tmux(), cx).await;
    fixture.choose_in_menu("invoices, in use", strings::END_SESSION, cx);
    fixture.frame(cx);
    let at = fixture.window(cx, |window, _| window.find(END).bounds().center());
    let_time_pass();
    fixture.click_at(at, MouseButton::Left, cx);
    wire.find(&more_windows(), cx);
    // The second click of a double click, and one more on the new button itself.
    for _ in 0..2 {
        assert!(fixture.texts(cx).contains("has 4 windows"));
        fixture.click_at(at, MouseButton::Left, cx);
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
        fixture.choose_in_menu("invoices, in use", strings::END_SESSION, cx);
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
        wire.find(&more_windows(), cx);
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

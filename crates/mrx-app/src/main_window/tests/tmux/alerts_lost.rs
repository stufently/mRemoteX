//! A connection comes back: nobody is called twice, and no question is lost.

use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, WORKS, at, away, claude};
use super::alerts_messages::FINISHED;
use super::going::{OURS, on_screen};
use super::listed::{PAUSE, listed};
use super::*;
use crate::terminal_view::REPORT_PAUSE;

#[gpui_kit::test]
async fn each_question_calls_once(cx: &mut TestAppContext) {
    let hook = |state, began| [claude(state, began)];
    // What was known, for how long before the loss, what is there now, and the alerts after it.
    let asked = || at(3, &hook(ASKS_NOW, 1));
    let works = |second, began| at(second, &hook(WORKS, began));
    let (same, later) = (at(66, &hook(ASKS_NOW, 1)), at(66, &hook(ASKS_NOW, 50)));
    // tmux 3.9 sends no time.
    let says = |second, text| at(second, &[]).hears(300, ["blocked", "question", text]);
    let cases: [(&str, Tmux, u64, Tmux, usize); 10] = [
        ("called before", asked(), 10, same.clone(), 0),
        ("another question", asked(), 10, later.clone(), 1),
        ("not called yet", asked(), 0, same.clone(), 1),
        ("the first question", works(3, 1), 0, later.clone(), 1),
        ("a new agent", at(3, &[]), 0, later, 1),
        ("an agent nobody saw", at(3, &[]), 0, same, 1),
        ("still at work", works(3, 1), 0, works(66, 50), 0),
        ("the same text", says(3, "Push?"), 10, says(66, "Push?"), 0),
        ("another text", says(3, "Push?"), 10, says(66, "Delete?"), 1),
        ("no text", says(3, ""), 10, says(66, ""), 1),
    ];
    for (what, before, known, after, expected) in cases {
        let (fixture, id, _server, wire) = away(&at(0, &[claude("idle:none", 0)]), cx).await;
        fixture.next_poll(&wire, &before, cx);
        fixture.wait(Duration::from_secs(known), cx);
        let called = alerts(cx).len();
        fixture.lose(0, cx);
        fixture.wait(LONG, cx);
        assert_eq!(alerts(cx).len(), called, "{what}: nobody knows more");
        let wire = fixture.shell(id, cx);
        wire.find(&after, cx);
        fixture.wait(LONG, cx);
        assert_eq!(alerts(cx).len() - called, expected, "{what}");
        assert_eq!(
            fixture
                .agents(cx)
                .read_with(cx, |agents, _| agents.unheard()),
            []
        );
    }
}

/// Somebody has answered the last question, not this one.
#[gpui_kit::test]
async fn an_old_answer_is_not_for_the_next_question(cx: &mut TestAppContext) {
    let says = |second, text| Tmux {
        clients: vec![(OURS, 3)],
        ..at(second, &[]).hears(300, ["blocked", "question", text])
    };
    let (fixture, id, _server, [wire, _]) = on_screen(&says(0, "Push?"), cx).await;
    fixture.window(cx, |window, cx| window.input("y", cx));
    fixture.next_poll(&wire, &says(3, "Push?"), cx);
    fixture.lose(0, cx);
    fixture.lose(1, cx);
    let wire = fixture.shell(id, cx);
    fixture.leave_window(cx);
    wire.find(&says(66, "Delete?"), cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx).len(), 1);
}

/// The agent still waits, as far as anybody knows.
#[gpui_kit::test]
async fn an_alert_outlives_the_connection(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = away(&at(0, &[claude(WORKS, 0)]), cx).await;
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 1)]), cx);
    fixture.wait(Duration::from_secs(10), cx);
    let shown = there(cx);
    assert_eq!(shown.len(), 1);
    fixture.lose(0, cx);
    fixture.wait(LONG, cx);
    assert_eq!(there(cx), shown);
    assert_eq!(*fixture.system.numbers.borrow(), [1, 0]);
    let wire = fixture.shell(id, cx);
    wire.find(&at(66, &[claude(WORKS, 60)]), cx);
    assert!(there(cx).is_empty());
}

/// The connection was there all the time, so the question is as new as it was.
#[gpui_kit::test]
async fn a_server_without_answers_loses_no_question(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&at(0, &[claude(WORKS, 0)]), cx).await;
    let asks = [claude(ASKS_NOW, 1)];
    fixture.next_poll(&wire, &at(3, &asks), cx);
    for _ in 0..3 {
        fixture.wait(PAUSE, cx);
        wire.answer(Err(ExecError::Timeout), cx);
    }
    assert_eq!(*fixture.system.numbers.borrow(), [1, 0]);
    fixture.wait(PAUSE * 10, cx);
    let shown = there(cx);
    assert_eq!(shown.len(), 1);
    wire.find(&at(42, &asks), cx);
    fixture.wait(LONG, cx);
    assert_eq!((alerts(cx).len(), there(cx)), (1, shown));
}

/// A click would lead to something else.
#[gpui_kit::test]
async fn a_message_goes_with_its_connection_and_its_session(cx: &mut TestAppContext) {
    let shows = |session| Tmux {
        clients: vec![(OURS, session)],
        ..Tmux::new(&[(3, "billing"), (7, "invoices")])
    };
    for (what, is_new_session) in [("connection", false), ("session", true)] {
        let (fixture, _, _server, [wire, _]) = on_screen(&shows(3), cx).await;
        fixture.show_tab(0, cx);
        // One is shown, and one waits for the end of the pause.
        for _ in 0..2 {
            fixture.writes(1, FINISHED, cx);
            fixture.wait(REPORT_PAUSE, cx);
        }
        assert_eq!(there(cx).len(), 1, "{what}");
        let before = alerts(cx).len();
        if is_new_session {
            fixture.next_poll(&wire, &shows(7), cx);
        } else {
            fixture.lose(1, cx);
            assert_eq!(there(cx).len(), 1, "the tab still has its text");
            fixture.update(cx, |main, window, cx| {
                let id = main.tabs.iter().nth(1).unwrap().id;
                main.reconnect(id, window, cx);
            });
            cx.run_until_parked();
        }
        assert!(there(cx).is_empty(), "{what}");
        fixture.wait(Duration::from_secs(5), cx);
        assert_eq!(alerts(cx).len(), before, "{what}");
    }
}

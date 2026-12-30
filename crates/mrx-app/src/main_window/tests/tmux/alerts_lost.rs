//! A connection comes back: what is old calls nobody, and what is new is not lost.

use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, WORKS, at, away, claude};
use super::listed::{PAUSE, listed};
use super::*;

#[gpui_kit::test]
async fn only_what_is_newer_than_the_loss_calls(cx: &mut TestAppContext) {
    let asks = claude(ASKS_NOW, 1);
    let later = claude(ASKS_NOW, 50);
    type Hooks<'a> = &'a [(u32, &'a str, &'a str, u64)];
    // What was known, for how long before the loss, what is there now, and the alerts after it.
    let cases: [(&str, Hooks<'_>, u64, Hooks<'_>, usize); 8] = [
        ("called before", &[asks], 10, &[asks], 0),
        ("another question", &[asks], 10, &[later], 1),
        ("not called yet", &[asks], 0, &[asks], 0),
        ("the first question", &[claude(WORKS, 1)], 0, &[later], 1),
        ("a new agent", &[], 0, &[later], 1),
        ("an agent nobody saw", &[], 0, &[asks], 0),
        // In the second of the last answer: it can have come after it.
        ("in that second", &[], 0, &[claude(ASKS_NOW, 3)], 1),
        (
            "still at work",
            &[claude(WORKS, 1)],
            0,
            &[claude(WORKS, 50)],
            0,
        ),
    ];
    for (what, before, known, after, expected) in cases {
        let (fixture, id, _server, wire) = away(&at(0, &[claude("idle:none", 0)]), cx).await;
        fixture.next_poll(&wire, &at(3, before), cx);
        fixture.wait(Duration::from_secs(known), cx);
        let called = alerts(cx).len();
        fixture.lose(0, cx);
        fixture.wait(LONG, cx);
        assert_eq!(alerts(cx).len(), called, "{what}: nobody knows more");
        let wire = fixture.shell(id, cx);
        wire.find(&at(66, after), cx);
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
    fixture.leave_window(cx);
    assert!(alerts(cx).is_empty(), "nobody knows");
    wire.find(&at(42, &asks), cx);
    assert_eq!(alerts(cx).len(), 1);
}

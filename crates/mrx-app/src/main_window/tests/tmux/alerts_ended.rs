//! Who is called when an agent has finished.

use super::super::alerting::{alerts, there};
use super::alerts::{LONG, READ, WORKS, at, away, claude};
use super::alerts_seen::shown;
use super::going::on_screen;
use super::*;

const DONE: &str = "done:none";

fn told(title: &str) -> (String, String) {
    (title.to_owned(), "billing on web-01".to_owned())
}

#[gpui_kit::test]
async fn an_agent_that_has_finished_calls_once(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = away(&at(0, &[claude(WORKS, 0)]), cx).await;
    fixture.next_poll(&wire, &at(3, &[claude(DONE, 3)]), cx);
    fixture.wait(Duration::from_millis(4900), cx);
    assert!(alerts(cx).is_empty(), "it can still go on");
    fixture.wait(Duration::from_millis(100) + READ, cx);
    let done = told("Claude has finished");
    assert_eq!(alerts(cx), std::slice::from_ref(&done));
    wire.find(&at(9, &[claude(DONE, 3)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!((alerts(cx).len(), there(cx).len()), (1, 1));
    wire.find(&at(20, &[claude(WORKS, 19)]), cx);
    assert!(there(cx).is_empty(), "it works again");
    fixture.next_poll(&wire, &at(23, &[claude("error:none", 22)]), cx);
    fixture.wait(READ, cx);
    assert_eq!(alerts(cx), [done, told("Claude has stopped with an error")]);
    assert_eq!(there(cx).len(), 1);
    assert!(fixture.system.numbers.borrow().is_empty(), "nobody waits");
}

/// What was over before somebody could hear of it is no news.
#[gpui_kit::test]
async fn an_old_end_calls_nobody(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = away(&at(20, &[claude(DONE, 0)]), cx).await;
    fixture.wait(LONG, cx);
    assert!(alerts(cx).is_empty(), "before the first answer");
    wire.find(&at(40, &[claude(WORKS, 39)]), cx);
    fixture.next_poll(&wire, &at(43, &[claude(DONE, 42)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx).len(), 1);
    for (second, began, expected) in [(80, 42, 1), (120, 100, 2)] {
        let last = fixture.tabs(cx) - 1;
        fixture.lose(last, cx);
        fixture.wait(LONG, cx);
        let wire = fixture.shell(id, cx);
        fixture.leave_window(cx);
        wire.find(&at(second, &[claude(DONE, began)]), cx);
        fixture.wait(LONG, cx);
        assert_eq!(alerts(cx).len(), expected, "the end of second {began}");
    }
}

#[gpui_kit::test]
async fn whoever_sees_the_end_is_not_called(cx: &mut TestAppContext) {
    let works = (WORKS, 0);
    for state in [DONE, "error:none"] {
        let before = alerts(cx).len();
        let (fixture, _, _server, [wire, _]) = on_screen(&shown(3, works, works), cx).await;
        fixture.next_poll(&wire, &shown(6, (state, 5), works), cx);
        fixture.wait(LONG, cx);
        fixture.show_tab(0, cx);
        fixture.wait(LONG, cx);
        assert_eq!(alerts(cx).len(), before, "{state}: it was on the screen");

        wire.find(&shown(30, works, works), cx);
        fixture.next_poll(&wire, &shown(33, (state, 32), works), cx);
        fixture.wait(LONG, cx);
        assert_eq!(
            (alerts(cx).len() - before, there(cx).len()),
            (1, 1),
            "{state}"
        );
        fixture.show_tab(1, cx);
        assert!(there(cx).is_empty(), "{state}");
    }
}

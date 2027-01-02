//! Whoever sees the agent is not called, and whoever is in another tab is.

use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, READ, WORKS, at, claude};
use super::going::{OURS, on_screen};
use super::*;

/// Our client shows the pane of Claude. Codex is in the window behind it.
pub fn shown(second: u64, claude_now: (&str, u64), codex_now: (&str, u64)) -> Tmux {
    let codex = (301, "codex", codex_now.0, codex_now.1);
    Tmux {
        clients: vec![(OURS, 3)],
        ..at(second, &[claude(claude_now.0, claude_now.1), codex])
    }
}

/// The window is in use all the time.
#[gpui_kit::test]
async fn only_an_agent_that_nobody_sees_calls(cx: &mut TestAppContext) {
    let (asks, works) = ((ASKS_NOW, 2), (WORKS, 0));
    // Who asks, the tab on the screen, and who calls.
    let cases = [
        ("on the screen", asks, works, 1, None),
        ("in another tab", asks, works, 0, Some("Claude is waiting")),
        ("in another pane", works, asks, 1, Some("Codex is waiting")),
    ];
    for (what, claude, codex, tab, expected) in cases {
        let before = alerts(cx).len();
        let (fixture, _, _server, [wire, _]) = on_screen(&shown(3, works, works), cx).await;
        fixture.show_tab(tab, cx);
        fixture.next_poll(&wire, &shown(6, claude, codex), cx);
        fixture.wait(LONG, cx);
        let titles = alerts(cx).split_off(before);
        let titles: Vec<_> = titles.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(titles, Vec::from_iter(expected), "{what}");
        assert_eq!(
            fixture.system.flashes.get(),
            0,
            "{what}: the window is in use"
        );
        assert_eq!(*fixture.system.numbers.borrow(), [1], "{what}");
        // Its agent would call as soon as the next window is in use.
        fixture.window(cx, |window, _| window.remove_window());
    }
}

#[gpui_kit::test]
async fn to_look_at_the_agent_takes_its_alert_away(cx: &mut TestAppContext) {
    let works = (WORKS, 0);
    let (fixture, _, _server, [wire, _]) = on_screen(&shown(3, works, works), cx).await;
    fixture.next_poll(&wire, &shown(6, (ASKS_NOW, 5), works), cx);
    fixture.wait(LONG, cx);
    assert!(alerts(cx).is_empty());
    fixture.show_tab(0, cx);
    fixture.wait(READ, cx);
    assert_eq!(there(cx).len(), 1, "it still waits");
    fixture.show_tab(1, cx);
    assert!(there(cx).is_empty());
    fixture.show_tab(0, cx);
    fixture.leave_window(cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx).len(), 1, "one is enough");
}

//! An agent that ends without a word: killed, or out of memory.

use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, WORKS, at, away, claude};
use super::*;

/// The option stays on the pane, but no process has its number any more.
fn killed(mut tmux: Tmux) -> Tmux {
    for line in &mut tmux.statuses {
        let mut parts: Vec<_> = line.rsplitn(4, ':').collect();
        parts[..3].fill("");
        parts.reverse();
        *line = parts.join(":");
    }
    tmux
}

/// tmux 3.9 goes on to say what it has heard, and a shell is in the foreground.
fn heard_before(mut tmux: Tmux) -> Tmux {
    tmux.statuses.clear();
    tmux
}

#[gpui_kit::test]
async fn the_next_poll_forgets_an_agent_that_was_killed(cx: &mut TestAppContext) {
    let hook = |state| at(3, &[claude(state, 2)]);
    let hears = |state| at(3, &[]).hears(300, [state, "permission", ""]);
    for (what, works, asks, gone) in [
        ("hook", hook(WORKS), hook(ASKS_NOW), killed(hook(ASKS_NOW))),
        (
            "tmux 3.9",
            hears("working"),
            hears("blocked"),
            heard_before(hears("blocked")),
        ),
    ] {
        let before = alerts(cx).len();
        let (fixture, _, _server, wire) = away(&works, cx).await;
        fixture.next_poll(&wire, &asks, cx);
        fixture.wait(LONG, cx);
        // The one answer that came late.
        wire.find(&asks, cx);
        let waits = "billing, Claude: needs your answer (permission)";
        assert_eq!(fixture.rows(cx), ["web-01", waits], "{what}");
        assert_eq!(alerts(cx).len() - before, 1, "{what}");
        assert_eq!(*fixture.system.numbers.borrow(), [1], "{what}");

        fixture.next_poll(&wire, &gone, cx);
        assert_eq!(fixture.rows(cx), ["web-01", "billing"], "{what}");
        assert!(there(cx).is_empty(), "{what}");
        assert_eq!(*fixture.system.numbers.borrow(), [1, 0], "{what}");
        let agents = fixture.agents(cx);
        assert!(agents.read_with(cx, |agents, _| agents.waiting().is_empty()));
    }
}

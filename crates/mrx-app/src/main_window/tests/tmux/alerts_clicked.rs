//! A click on an alert leads to the agent.

use mrx_core::Command;

use super::super::agents::ASKS;
use super::super::alerting::{alerts, there};
use super::alerts::{ASKS_NOW, LONG, WORKS, at, away, claude};
use super::going::{OURS, on_screen};
use super::listed::PAUSE;
use super::*;

const GONE: &str = "The agent or the tab of this notification was not found.";

/// Claude is on the screen of our client, and Codex behind it.
fn codex(second: u64, state: &str) -> Tmux {
    Tmux {
        clients: vec![(OURS, 3)],
        ..at(second, &[claude(WORKS, 0), (301, "codex", state, second)])
    }
}

/// The tab with the shell is on the screen, and Codex has called.
async fn called(
    others: bool,
    cx: &mut TestAppContext,
) -> (Fixture, NodeId, TcpListener, Wire, String) {
    let (fixture, id, server, [wire, _]) = on_screen(&codex(3, WORKS), cx).await;
    fixture.show_tab(0, cx);
    fixture.leave_window(cx);
    let mut asks = codex(6, "blocked:question");
    if others {
        asks.clients.push((99, 3));
    }
    fixture.next_poll(&wire, &asks, cx);
    fixture.next_poll(&wire, &asks, cx);
    fixture.next_poll(&wire, &asks, cx);
    let tags = there(cx);
    assert_eq!(tags.len(), 1);
    (fixture, id, server, wire, tags.concat())
}

impl Fixture {
    fn is_in_use(&self, cx: &mut TestAppContext) -> bool {
        self.window(cx, |window, _| window.is_window_active())
    }
}

#[gpui_kit::test]
async fn a_click_brings_the_pane_to_the_front(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire, tag) = called(false, cx).await;
    fixture.click_alert(&tag, cx);
    assert!(fixture.is_in_use(cx));
    assert_eq!(
        (fixture.active(cx), wire.wanted_pane()),
        (Some(1), Some(301))
    );
    assert!(there(cx).is_empty());
}

#[gpui_kit::test]
async fn others_at_the_session_are_asked_about(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire, tag) = called(true, cx).await;
    fixture.click_alert(&tag, cx);
    assert!(fixture.is_in_use(cx));
    assert!(
        fixture
            .texts(cx)
            .contains("Switch it to this agent for them, too?")
    );
    assert_eq!((fixture.active(cx), wire.polls()), (Some(0), 0));
    fixture.choose("agent-agree", cx);
    assert_eq!(
        (fixture.active(cx), wire.wanted_pane()),
        (Some(1), Some(301))
    );
}

#[gpui_kit::test]
async fn an_agent_that_is_gone_is_told(cx: &mut TestAppContext) {
    for is_deleted in [true, false] {
        let (fixture, id, _server, wire, tag) = called(false, cx).await;
        if is_deleted {
            fixture.run(Command::Remove { id }, cx);
            assert!(there(cx).is_empty());
        } else {
            fixture.lose(0, cx);
            fixture.lose(1, cx);
        }
        fixture.click_alert(&tag, cx);
        assert!(fixture.is_in_use(cx));
        assert!(fixture.is_told(GONE, cx), "deleted: {is_deleted}");
        assert_eq!(wire.polls(), 0);
    }
}

#[gpui_kit::test]
async fn an_open_dialog_comes_first(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire, tag) = called(false, cx).await;
    fixture.click("settings", cx);
    fixture.leave_window(cx);
    fixture.click_alert(&tag, cx);
    assert!(fixture.is_in_use(cx) && fixture.has_dialog(cx));
    assert!(fixture.is_told("Close the open dialog first.", cx));
    assert_eq!((fixture.active(cx), wire.polls()), (Some(0), 0));
}

#[gpui_kit::test]
async fn one_alert_for_several_leads_to_the_next(cx: &mut TestAppContext) {
    let hooks = |first, state| {
        let mut hooks = [300, 301, 302, 303].map(|pane| (pane, "claude", state, 2));
        hooks[0].2 = first;
        hooks
    };
    let (fixture, _, _server, wire) = away(&at(2, &hooks(WORKS, WORKS)), cx).await;
    fixture.next_poll(&wire, &at(3, &hooks(ASKS_NOW, ASKS_NOW)), cx);
    fixture.wait(LONG, cx);
    wire.find(&at(66, &hooks(WORKS, ASKS_NOW)), cx);
    let tags = there(cx);
    assert_eq!(tags.len(), 1);
    fixture.click_alert(&tags[0], cx);
    let client = fixture.wire(1, cx);
    fixture.event(1, SessionEvent::LoggedIn, cx);
    client.find(&at(66, &hooks(WORKS, ASKS_NOW)), cx);
    assert_eq!(client.pane_of_client(), Some(301));
}

/// The address and the user of a quick connection do not go to Windows.
#[gpui_kit::test]
async fn a_tab_without_tmux_comes_to_the_front(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.quick("connect", port, cx);
    fixture.quick("connect", port, cx);
    fixture.say_connected(cx);
    fixture.leave_window(cx);
    fixture.writes(0, ASKS, cx);
    // A server that says nothing ends the tab later.
    fixture.wait(PAUSE * 3, cx);
    let alert = ("Claude is waiting", "In a quick connection");
    assert_eq!(alerts(cx), [(alert.0.to_owned(), alert.1.to_owned())]);
    assert_eq!(fixture.active(cx), Some(1));
    let tags = there(cx);
    fixture.click_alert(&tags[0], cx);
    assert_eq!(fixture.active(cx), Some(0));

    // The tab is closed before the click.
    fixture.leave_window(cx);
    fixture.close_tab(0, cx);
    fixture.click_alert(&tags[0], cx);
    assert!(fixture.is_told(GONE, cx));
}

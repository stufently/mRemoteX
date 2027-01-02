//! What programs in the tabs tell a person: OSC 9 and OSC 777.

use super::super::agents::ASKS;
use super::super::alerting::{alerts, there};
use super::super::shell_fixture::shell;
use super::alerts::{LONG, READ, WORKS, at, claude};
use super::going::{OURS, on_screen};
use super::*;
use crate::terminal_view::REPORT_PAUSE;

pub const FINISHED: &str = "\x1b]9;Task finished\x07";
const WORKS_NOW: &str = "\x1b]7501;state=working:app=claude-code\x07";
const DONE: &str = "\x1b]7501;state=done:app=claude-code\x07";

fn from(title: &str, text: &str) -> (String, String) {
    (title.to_owned(), text.to_owned())
}

/// Two tabs of one server. The second one is on the screen of the window in use.
async fn two_tabs(cx: &mut TestAppContext) -> (Fixture, TcpListener) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    for index in 0..2 {
        fixture.open_server(id, cx);
        fixture.event(index, SessionEvent::Connected, cx);
    }
    (fixture, server)
}

#[gpui_kit::test]
async fn a_message_of_a_hidden_tab_leads_to_it(cx: &mut TestAppContext) {
    let (fixture, _server) = two_tabs(cx).await;
    fixture.writes(1, FINISHED, cx);
    fixture.writes(0, "\x07\x1b]9;4;1;50\x07", cx);
    fixture.wait(LONG, cx);
    assert!(alerts(cx).is_empty(), "on the screen, a bell, and progress");
    fixture.writes(0, FINISHED, cx);
    assert_eq!(alerts(cx), [from("Message from web-01", "Task finished")]);
    assert_eq!(fixture.system.flashes.get(), 0);
    let tags = there(cx);
    fixture.click_alert(&tags[0], cx);
    assert_eq!(fixture.active(cx), Some(0));
    assert!(there(cx).is_empty());

    fixture.writes(1, FINISHED, cx);
    assert_eq!(there(cx).len(), 1);
    fixture.close_tab(1, cx);
    assert!(there(cx).is_empty(), "there is no such tab");
}

#[gpui_kit::test]
async fn many_messages_are_one_alert(cx: &mut TestAppContext) {
    let (fixture, _server) = two_tabs(cx).await;
    for number in 1..=20 {
        fixture.writes(0, &format!("\x1b]9;step {number}\x07"), cx);
        fixture.wait(REPORT_PAUSE, cx);
    }
    assert_eq!(alerts(cx), [from("Message from web-01", "step 1")]);
    fixture.wait(Duration::from_secs(3), cx);
    assert_eq!(alerts(cx)[1..], [from("Message from web-01", "step 20")]);
    assert_eq!(there(cx).len(), 1, "the newer one takes its place");
    fixture.show_tab(0, cx);
    assert!(there(cx).is_empty());
}

/// A server must not speak for the program, or hide and turn around what stands there.
#[gpui_kit::test]
async fn a_message_has_only_safe_text(cx: &mut TestAppContext) {
    let (fixture, _server) = two_tabs(cx).await;
    let long = "x".repeat(5000);
    for (output, text) in [
        ("\x1b]9;one\x1b[2Jtwo\x07", None),
        (
            "\x1b]777;notify;mRemoteX\u{202e};a\r\nb\u{9b}c\x1b\\",
            Some("mRemoteX\u{fffd}: a  b\u{fffd}c".to_owned()),
        ),
        (
            &format!("\x1b]9;{long}\x07"),
            Some(format!("{}…", "x".repeat(200))),
        ),
    ] {
        let before = alerts(cx).len();
        fixture.writes(0, output, cx);
        fixture.wait(LONG, cx);
        let expected = text.map(|text| from("Message from web-01", &text));
        assert_eq!(alerts(cx)[before..], Vec::from_iter(expected));
    }
}

/// An agent whose state is known is told of by its state.
#[gpui_kit::test]
async fn an_agent_does_not_call_twice(cx: &mut TestAppContext) {
    let (fixture, _server) = two_tabs(cx).await;
    fixture.writes(0, &format!("{ASKS}{FINISHED}"), cx);
    fixture.wait(LONG, cx);
    let mut expected = vec![from("Claude is waiting", "web-01")];
    assert_eq!(alerts(cx), expected);
    // The message comes alone, before the alert of the state or after it.
    fixture.writes(0, WORKS_NOW, cx);
    for (state, title) in [(ASKS, "Claude is waiting"), (DONE, "Claude has finished")] {
        fixture.writes(0, state, cx);
        fixture.wait(Duration::from_secs(1), cx);
        fixture.writes(0, FINISHED, cx);
        fixture.wait(LONG, cx);
        expected.push(from(title, "web-01"));
        assert_eq!(alerts(cx), expected);
    }

    let ours = |tmux: Tmux| Tmux {
        clients: vec![(OURS, 3)],
        ..tmux
    };
    // Without hooks nobody knows what it does.
    let silent = ours(at(3, &[]).runs(300, "claude"));
    for (tmux, expected) in [(ours(at(3, &[claude(WORKS, 0)])), 0), (silent, 1)] {
        let before = alerts(cx).len();
        let (fixture, _, _server, _wires) = on_screen(&tmux, cx).await;
        fixture.show_tab(0, cx);
        fixture.writes(1, FINISHED, cx);
        let told = alerts(cx).split_off(before);
        assert_eq!(told.len(), expected);
        for alert in told {
            assert_eq!(
                alert,
                from("Message from billing on web-01", "Task finished")
            );
        }
    }
}

/// The pause after an end still shows a guess, but the end is known.
#[gpui_kit::test]
async fn a_message_after_the_first_report_is_silent(cx: &mut TestAppContext) {
    let ours = |tmux: Tmux| Tmux {
        clients: vec![(OURS, 3)],
        ..tmux
    };
    let silent = ours(at(0, &[]).runs(300, "claude"));
    let (fixture, _, _server, [wire, _]) = on_screen(&silent, cx).await;
    fixture.show_tab(0, cx);
    fixture.next_poll(&wire, &ours(at(6, &[claude("done:none", 6)])), cx);
    fixture.writes(1, FINISHED, cx);
    assert!(alerts(cx).is_empty());
    fixture.wait(Duration::from_secs(5) + READ, cx);
    let done = from("Claude has finished", "billing on web-01");
    assert_eq!(alerts(cx), [done]);
}

/// Otherwise the last question of the agent would come back with it.
#[gpui_kit::test]
async fn a_message_is_no_report_of_an_agent(cx: &mut TestAppContext) {
    let (fixture, _server) = two_tabs(cx).await;
    fixture.writes(1, ASKS, cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    fixture.show_tab(0, cx);
    fixture.wait(REPORT_PAUSE, cx);
    fixture.writes(1, FINISHED, cx);
    // Less than an agent has to go on after an answer.
    fixture.wait(Duration::from_secs(7), cx);
    assert!(alerts(cx).is_empty());
    assert_eq!(*fixture.system.numbers.borrow(), [1, 0]);
}

#[gpui_kit::test]
async fn a_local_shell_can_tell_something(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    fixture.leave_window(cx);
    fixture.writes(0, FINISHED, cx);
    let (title, text) = alerts(cx).remove(0);
    assert!(title.contains("Command Prompt"), "{title}");
    assert_eq!(text, "Task finished");
    assert_eq!(fixture.system.flashes.get(), 1);
}

//! An agent gets its answer from a button of the alert, or nothing at all.

use super::super::agents::ASKS;
use super::super::alerting::{alerts, buttons, there};
use super::alerts::{ASKS_NOW, WORKS, at, away, claude};
use super::alerts_text::{sample, shows};
use super::ending::said;
use super::*;
use crate::settings;

const BASH: &str = "claude-2.1.358-bash-70";
const CHANGED: &str = "The question has changed. Nothing was sent.";
const UNKNOWN: &str = "Nobody knows whether the answer has arrived.";
const NOT_SENT: &str = "The answer was not sent";
const WORKS_NOW: &str = "\x1b]7501;state=working:app=claude-code\x07";

/// Claude asks with this on its screen, and its alert is there. Gives its tag.
async fn called(name: &str, cx: &mut TestAppContext) -> (Fixture, TcpListener, Wire, String) {
    let agent = name.split('-').next().unwrap();
    let (fixture, _, server, wire) = away(&at(0, &[(300, agent, WORKS, 0)]), cx).await;
    shows(&wire, 300, ASKS_NOW, name);
    for second in [3, 6, 9, 12] {
        fixture.next_poll(&wire, &at(second, &[(300, agent, ASKS_NOW, 3)]), cx);
    }
    let tag = there(cx).pop().expect("nobody was called");
    (fixture, server, wire, tag)
}

fn labels(cx: &TestAppContext) -> Vec<String> {
    buttons(cx).into_iter().map(|(_, label)| label).collect()
}

fn id_of(label: &str, cx: &TestAppContext) -> String {
    let button = buttons(cx).into_iter().find(|(_, of)| of == label);
    button.expect(label).0
}

impl Wire {
    /// The digit that the only script would press. None: it does something else.
    fn pressed(&self) -> Option<String> {
        let polls = self.polls.borrow();
        assert_eq!(polls.len(), 1, "one at a time");
        let (_, after) = polls[0].script.split_once("'send-keys -t %300 -l ")?;
        Some(after.split(' ').next().unwrap().to_owned())
    }
}

impl Fixture {
    fn is_active(&self, cx: &mut TestAppContext) -> bool {
        self.window(cx, |window, _| window.is_window_active())
    }
}

#[gpui_kit::test]
async fn a_button_sends_one_key(cx: &mut TestAppContext) {
    for (label, digit) in [("Yes", "1"), ("No", "4")] {
        let (fixture, _server, wire, tag) = called(BASH, cx).await;
        assert_eq!(labels(cx), ["Yes", "No", "Open"]);
        let id = id_of(label, cx);
        fixture.respond(&tag, Some(&id), cx);
        assert_eq!(wire.pressed().as_deref(), Some(digit));
        assert!(there(cx).is_empty());
        // Windows can tell of it twice, and keeps it for a while.
        fixture.respond(&tag, Some(&id), cx);
        wire.say(&said("~SENT\n~R0\n", ""), cx);
        fixture.respond(&tag, Some(&id), cx);
        assert!(wire.polls() == 0 || wire.pressed().is_none());
        assert_eq!(*fixture.system.numbers.borrow(), [1, 0], "it is answered");
        assert!(!fixture.is_active(cx), "nobody has to leave their work");
        assert_eq!(fixture.notices(cx), 0);
    }
}

/// It can have a second question at the same time, and says nothing between the answers.
#[gpui_kit::test]
async fn qwen_waits_until_it_says_something_else(cx: &mut TestAppContext) {
    let (fixture, _server, wire, tag) = called("qwen-0.36.0-bash-130", cx).await;
    fixture.respond(&tag, Some(&id_of("No", cx)), cx);
    wire.say(&said("~SENT\n~R0\n", ""), cx);
    assert_eq!(*fixture.system.numbers.borrow(), [1]);
    fixture.next_poll(&wire, &at(20, &[(300, "qwen", WORKS, 19)]), cx);
    assert_eq!(*fixture.system.numbers.borrow(), [1, 0]);
}

/// The person has to know that the agent still waits, or that nobody knows it.
#[gpui_kit::test]
async fn an_answer_that_does_not_arrive_is_told(cx: &mut TestAppContext) {
    type Say = Box<dyn Fn(&str) -> Answer>;
    let cases: [(Say, &str); 5] = [
        (Box::new(said("~CHANGED\n", "")), CHANGED),
        (Box::new(said("~R1\n", "")), UNKNOWN),
        (Box::new(|_| Err(ExecError::Timeout)), UNKNOWN),
        (Box::new(|_| Err(ExecError::Lost)), UNKNOWN),
        (Box::new(|_| Err(ExecError::NoChannel)), NOT_SENT),
    ];
    for (say, text) in cases {
        let (fixture, _server, wire, tag) = called(BASH, cx).await;
        fixture.respond(&tag, Some(&id_of("No", cx)), cx);
        assert_eq!(wire.pressed().as_deref(), Some("4"));
        wire.say(&say, cx);
        assert!(fixture.is_told(text, cx), "{text}");
        assert!(fixture.is_active(cx));
        assert_eq!(fixture.tabs(cx), 2, "the session of the agent opens");
        assert_eq!(
            wire.polls
                .borrow()
                .iter()
                .filter(|poll| poll.script.contains("send-keys"))
                .count(),
            0
        );
    }
}

#[gpui_kit::test]
async fn an_old_button_answers_nothing(cx: &mut TestAppContext) {
    for case in [
        "another start",
        "another digit",
        "no secret",
        "it goes on",
        "opened",
    ] {
        let (fixture, _server, wire, tag) = called(BASH, cx).await;
        let id = id_of("No", cx);
        let (secret, _) = id.split_once(':').unwrap();
        let pressed = match case {
            "another start" => "MRX0123456789abcdef:4".to_owned(),
            "another digit" => format!("{secret}:2"),
            "no secret" => "4".to_owned(),
            _ => id.clone(),
        };
        match case {
            "it goes on" => fixture.next_poll(&wire, &at(20, &[claude(WORKS, 19)]), cx),
            "opened" => fixture.click_alert(&tag, cx),
            _ => {}
        }
        fixture.respond(&tag, Some(&pressed), cx);
        assert!(fixture.is_told(CHANGED, cx), "{case}");
        let polls = wire.polls.borrow();
        let keys = polls
            .iter()
            .filter(|poll| poll.script.contains("send-keys"));
        assert_eq!(keys.count(), 0, "{case}");
    }
}

#[gpui_kit::test]
async fn only_a_question_that_is_seen_has_buttons(cx: &mut TestAppContext) {
    for (name, expected) in [
        ("claude-2.1.358-long-130", &["Open"][..]),
        ("claude-2.1.358-hid-130", &["Open"]),
        ("claude-2.1.335-fetch-130", &[]),
    ] {
        let _called = called(name, cx).await;
        assert_eq!(labels(cx), expected, "{name}");
    }
    // Without the text nobody sees what they agree to.
    let (fixture, _server, wire, tag) = called(BASH, cx).await;
    let id = id_of("Yes", cx);
    fixture.window(cx, |_, cx| {
        settings::change(cx, |settings| settings.notify_text = false);
    });
    fixture.respond(&tag, Some(&id), cx);
    assert!(wire.polls() == 0 || wire.pressed().is_none());
    let (fixture, _server, wire, tag) = called(BASH, cx).await;
    let id = id_of("Yes", cx);
    fixture.window(cx, |_, cx| {
        settings::change(cx, |settings| settings.notify_answer = false);
    });
    // Windows still has the buttons from before.
    fixture.respond(&tag, Some(&id), cx);
    assert!(wire.polls() == 0 || wire.pressed().is_none());
    fixture.leave_window(cx);
    fixture.next_poll(&wire, &at(20, &[claude(WORKS, 19)]), cx);
    for second in [23, 26, 29, 32] {
        fixture.next_poll(&wire, &at(second, &[claude(ASKS_NOW, 22)]), cx);
    }
    assert!(alerts(cx).pop().unwrap().1.contains("touch /tmp/made"));
    assert_eq!(labels(cx), [""; 0]);
}

/// The terminal of the tab is the screen, and the reports of the agent say which question it is.
#[gpui_kit::test]
async fn a_tab_without_tmux_gets_the_key_too(cx: &mut TestAppContext) {
    let screen = |name: &str| format!("\x1b[2J\x1b[H{}", sample(name).replace('\n', "\r\n"));
    for (change, sent) in [
        (String::new(), "4"),
        // The same question once more.
        (ASKS.to_owned(), "4"),
        (screen("claude-2.1.358-said-short-130"), ""),
        (screen("claude-2.1.358-fetch-130"), ""),
        // Another one that looks the same.
        (format!("{WORKS_NOW}{ASKS}"), ""),
        (WORKS_NOW.to_owned(), ""),
    ] {
        let fixture = Fixture::new(cx).await;
        let (_server, port) = silent_server();
        fixture.quick("connect", port, cx);
        fixture.quick("connect", port, cx);
        fixture.say_connected(cx);
        fixture.leave_window(cx);
        let wire = fixture.wire(0, cx);
        fixture.writes(0, &format!("{}{ASKS}", screen(BASH)), cx);
        fixture.wait(super::alerts::LONG, cx);
        assert_eq!(labels(cx), ["Yes", "No", "Open"]);
        let (tag, id) = (there(cx).pop().unwrap(), id_of("No", cx));
        // Between the last look of the window and the press.
        fixture.update(cx, |main, _, _| {
            let tab = main.tabs.iter().next().unwrap();
            tab.show(&change);
            // The window does not know it yet, so only this keeps the key back.
            let question = tab.screen_of(mrx_core::Agent::Claude).1;
            assert_eq!(question.is_some(), change != WORKS_NOW, "{change:?}");
        });
        fixture.respond(&tag, Some(&id), cx);
        fixture.respond(&tag, Some(&id), cx);
        assert_eq!(wire.sent(), sent, "{change:?}");
        assert_eq!(fixture.is_told(CHANGED, cx), sent.is_empty(), "{change:?}");
    }
}

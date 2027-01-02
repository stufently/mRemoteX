//! What the agent asks or has said last is in the alert, read from its screen.

use super::super::agents::ASKS;
use super::super::alerting::alerts;
use super::alerts::{ASKS_NOW, LONG, WORKS, at, away, claude};
use super::going::{OURS, on_screen};
use super::listed::PAUSE;
use super::wire::PaneScreen;
use super::*;
use crate::settings;

const DONE: &str = "done:none";
const SAID: &str = "The build is green, all 14 tests pass.";
const PERMISSION: &str = "Do you want to proceed?\ntouch /tmp/made";

/// A real screen, as `mrx-agent` reads it.
pub fn sample(name: &str) -> String {
    let folder = "../mrx-agent/tests/screen/samples";
    std::fs::read_to_string(format!("{folder}/{name}.txt")).unwrap()
}

pub fn shows(wire: &Wire, pane: u32, state: &str, name: &str) {
    let agent = name.split('-').next().unwrap();
    let screen = PaneScreen::of(pane, agent, state, &sample(name));
    *wire.screen.borrow_mut() = Some(screen);
}

fn told(title: &str, text: &str) -> (String, String) {
    (title.to_owned(), text.to_owned())
}

/// Claude works, and then it is in this state for long enough.
async fn after(
    state: &str,
    shown: (&str, &str),
    change: impl FnOnce(&Fixture, &Wire, &mut TestAppContext),
    cx: &mut TestAppContext,
) -> (Vec<(String, String)>, usize) {
    let before = alerts(cx).len();
    let (fixture, _, _server, wire) = away(&at(0, &[claude(WORKS, 0)]), cx).await;
    shows(&wire, 300, shown.0, shown.1);
    change(&fixture, &wire, cx);
    for second in [3, 6, 9, 12] {
        fixture.next_poll(&wire, &at(second, &[claude(state, 3)]), cx);
    }
    let looks = wire.looks.borrow().len();
    (alerts(cx).split_off(before), looks)
}

#[gpui_kit::test]
async fn an_alert_has_the_question_or_the_answer(cx: &mut TestAppContext) {
    let waits = told("Claude is waiting: billing on web-01", PERMISSION);
    let nothing = |title| told(title, "billing on web-01");
    let (bash, short) = ("claude-2.1.358-bash-70", "claude-2.1.358-said-short-130");
    for (state, shown, expected) in [
        (ASKS_NOW, (ASKS_NOW, bash), waits),
        // It goes on by now, or the version is not known.
        (ASKS_NOW, (WORKS, bash), nothing("Claude is waiting")),
        (
            ASKS_NOW,
            (ASKS_NOW, "claude-2.1.335-fetch-130"),
            nothing("Claude is waiting"),
        ),
        (
            DONE,
            (DONE, short),
            told("Claude has finished: billing on web-01", SAID),
        ),
        (
            "error:none",
            (DONE, bash),
            nothing("Claude has stopped with an error"),
        ),
    ] {
        let (told, looks) = after(state, shown, |_, _, _| {}, cx).await;
        assert_eq!((told, looks), (vec![expected], 1), "{state} {shown:?}");
    }
}

/// Answers each poll in the second in which it comes.
fn until_look(count: usize, fixture: &Fixture, wire: &Wire, tmux: &Tmux, cx: &mut TestAppContext) {
    for _ in 0..10 {
        fixture.wait(Duration::from_secs(1), cx);
        if wire.looks.borrow().len() < count && wire.polls() > 0 {
            wire.find(tmux, cx);
        }
        if wire.looks.borrow().len() == count {
            return;
        }
    }
    panic!("nobody looks");
}

/// The notification is more important than its text.
#[gpui_kit::test]
async fn a_slow_server_does_not_hold_an_alert(cx: &mut TestAppContext) {
    let bash = (ASKS_NOW, "claude-2.1.358-bash-70");
    let (fixture, _, _server, wire) = away(&at(0, &[claude(WORKS, 0)]), cx).await;
    shows(&wire, 300, bash.0, bash.1);
    wire.is_slow.set(true);
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 3)]), cx);
    until_look(1, &fixture, &wire, &at(6, &[claude(ASKS_NOW, 3)]), cx);
    fixture.wait(Duration::from_millis(1900), cx);
    assert_eq!(alerts(cx), []);
    fixture.wait(Duration::from_millis(100), cx);
    let plain = told("Claude is waiting", "billing on web-01");
    assert_eq!(alerts(cx), std::slice::from_ref(&plain));
    let late = PaneScreen::of(300, "claude", bash.0, &sample(bash.1));
    wire.say(&|n| Ok(late.output(n)), cx);
    assert_eq!(alerts(cx), [plain], "it comes once");

    // Nobody wants it any more before the text is there.
    fixture.wait(PAUSE, cx);
    wire.find(&at(20, &[claude(WORKS, 19)]), cx);
    fixture.next_poll(&wire, &at(23, &[claude(ASKS_NOW, 22)]), cx);
    until_look(2, &fixture, &wire, &at(26, &[claude(ASKS_NOW, 22)]), cx);
    fixture.window(cx, |_, cx| {
        settings::change(cx, |settings| settings.notifications = false);
    });
    wire.say(&|n| Ok(late.output(n)), cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx).len(), 1);
}

#[gpui_kit::test]
async fn whoever_wants_no_text_gets_none(cx: &mut TestAppContext) {
    let shown = (ASKS_NOW, "claude-2.1.358-bash-70");
    let no_text = |fixture: &Fixture, _: &Wire, cx: &mut TestAppContext| {
        fixture.window(cx, |_, cx| {
            settings::change(cx, |settings| settings.notify_text = false);
        });
    };
    let found = after(ASKS_NOW, shown, no_text, cx).await;
    let plain = told("Claude is waiting", "billing on web-01");
    assert_eq!(found, (vec![plain], 0));
}

/// The box can go off while the screen is being read.
#[gpui_kit::test]
async fn a_text_that_comes_too_late_for_the_setting_is_left_out(cx: &mut TestAppContext) {
    let bash = (ASKS_NOW, "claude-2.1.358-bash-70");
    let (fixture, _, _server, wire) = away(&at(0, &[claude(WORKS, 0)]), cx).await;
    shows(&wire, 300, bash.0, bash.1);
    wire.is_slow.set(true);
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 3)]), cx);
    until_look(1, &fixture, &wire, &at(6, &[claude(ASKS_NOW, 3)]), cx);
    fixture.window(cx, |_, cx| {
        settings::change(cx, |settings| settings.notify_text = false);
    });
    let late = PaneScreen::of(300, "claude", bash.0, &sample(bash.1));
    wire.say(&|n| Ok(late.output(n)), cx);
    assert_eq!(alerts(cx), [told("Claude is waiting", "billing on web-01")]);
}

/// The state comes from the agent, and the text from the terminal of the tab.
#[gpui_kit::test]
async fn a_tab_without_tmux_has_the_text_too(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.quick("connect", port, cx);
    fixture.quick("connect", port, cx);
    fixture.say_connected(cx);
    fixture.leave_window(cx);
    let on_screen = |name| sample(name).replace('\n', "\r\n");
    fixture.writes(
        0,
        &format!("{}{ASKS}", on_screen("claude-2.1.358-bash-70")),
        cx,
    );
    fixture.update(cx, |main, _, _| {
        main.tabs.iter().next().unwrap().scroll_up(5)
    });
    fixture.wait(LONG, cx);
    let place = "In a quick connection";
    assert_eq!(
        alerts(cx),
        [told(&format!("Claude is waiting: {place}"), PERMISSION)]
    );
}

/// Without hooks the message of the program says little, but the agent is known.
#[gpui_kit::test]
async fn a_message_brings_the_words_of_a_silent_agent(cx: &mut TestAppContext) {
    let title = "Message from billing on web-01";
    let both = |text: &str| format!("Answer ready\n{text}");
    for (name, runs, message, expected) in [
        (
            "claude-2.1.358-said-short-130",
            &[300][..],
            "Answer ready",
            both(SAID),
        ),
        (
            "claude-2.1.358-bash-70",
            &[300],
            "Answer ready",
            both(PERMISSION),
        ),
        // The program has said it itself.
        (
            "claude-2.1.358-said-short-130",
            &[300],
            SAID,
            SAID.to_owned(),
        ),
        (
            "claude-2.1.358-said-short-130",
            &[300],
            "Claude: The build is green, all 14…",
            "Claude: The build is green, all 14…".to_owned(),
        ),
        (
            "claude-2.1.358-said-short-130",
            &[300],
            "Claude: **The build is green**, all 14 tests: they…",
            "Claude: **The build is green**, all 14 tests: they…".to_owned(),
        ),
        // Nobody knows what runs there.
        (
            "claude-2.1.358-said-short-130",
            &[],
            "Answer ready",
            "Answer ready".to_owned(),
        ),
    ] {
        let before = alerts(cx).len();
        let tmux = Tmux {
            clients: vec![(OURS, 3)],
            ..at(3, &[])
        };
        let tmux = runs
            .iter()
            .fold(tmux, |tmux, pane| tmux.runs(*pane, "claude"));
        let (fixture, _, _server, [wire, _]) = on_screen(&tmux, cx).await;
        shows(&wire, 300, WORKS, name);
        fixture.show_tab(0, cx);
        fixture.writes(1, &format!("\x1b]9;{message}\x07"), cx);
        fixture.wait(Duration::from_secs(1), cx);
        assert_eq!(alerts(cx)[before..], [told(title, &expected)], "{name}");
        assert_eq!(wire.looks.borrow().len(), runs.len());
    }
}

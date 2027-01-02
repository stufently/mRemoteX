//! Who is called when an agent waits, and what the taskbar button says.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::super::agents::ASKS;
use super::super::alerting::{alerts, there};
use super::listed::{PAUSE, listed};
use super::*;

pub const ASKS_NOW: &str = "blocked:permission";
pub const WORKS: &str = "working:none";
/// Longer than a question has to last.
pub const LONG: Duration = Duration::from_secs(10);
/// How long an alert waits for the screen of its agent, if a poll is on its way and brings nothing.
pub const READ: Duration = Duration::from_secs(2);

/// So many seconds after the first poll. The hooks: the pane, the agent, its state and when that
/// began.
pub fn at(second: u64, hooks: &[(u32, &str, &str, u64)]) -> Tmux {
    let tmux = Tmux {
        windows: 5,
        now: 1_798_300_200 + second,
        ..Tmux::new(&[(3, "billing")])
    };
    hooks
        .iter()
        .fold(tmux, |tmux, (pane, agent, state, began)| {
            tmux.hook(*pane, agent, state, second - began)
        })
}

pub fn claude(state: &str, began: u64) -> (u32, &str, &str, u64) {
    (300, "claude", state, began)
}

/// The server is known, and somebody works in another program.
pub async fn away(first: &Tmux, cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let listed = listed(first, cx).await;
    listed.0.leave_window(cx);
    listed
}

impl Fixture {
    pub fn next_poll(&self, wire: &Wire, tmux: &Tmux, cx: &mut TestAppContext) {
        self.wait(PAUSE, cx);
        wire.find(tmux, cx);
    }
}

#[gpui_kit::test]
async fn a_question_that_lasts_calls_once(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = away(&at(0, &[claude(WORKS, 0)]), cx).await;
    let system = fixture.system.clone();
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 2)]), cx);
    assert_eq!(*system.numbers.borrow(), [1], "at once");
    fixture.next_poll(&wire, &at(6, &[claude(ASKS_NOW, 2)]), cx);
    fixture.wait(Duration::from_millis(2900), cx);
    assert!(alerts(cx).is_empty());
    assert_eq!(system.flashes.get(), 0);
    // Without a poll.
    fixture.wait(Duration::from_millis(100) + READ, cx);
    let alert = (
        "Claude is waiting".to_owned(),
        "billing on web-01".to_owned(),
    );
    assert_eq!(alerts(cx), std::slice::from_ref(&alert));
    assert_eq!(system.flashes.get(), 1);

    // Claude tells of the same question again after a while.
    wire.find(&at(9, &[claude(ASKS_NOW, 8)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!((alerts(cx).len(), there(cx).len()), (1, 1));
    wire.find(&at(69, &[claude(WORKS, 68)]), cx);
    assert!(there(cx).is_empty());
    assert_eq!(*system.numbers.borrow(), [1, 0]);

    fixture.next_poll(&wire, &at(72, &[claude(ASKS_NOW, 71)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx), [alert.clone(), alert]);
    assert_eq!(system.flashes.get(), 2);
}

#[gpui_kit::test]
async fn an_answer_in_time_calls_nobody(cx: &mut TestAppContext) {
    let ours = |tmux: Tmux| Tmux {
        clients: vec![(super::going::OURS, 3)],
        ..tmux
    };
    // tmux 3.9 goes on to say that the agent waits.
    let hears = |state| ours(at(3, &[])).hears(300, [state, "question", ""]);
    let hook = |state| ours(at(3, &[claude(state, 2)]));
    for (working, asks) in [
        (hook(WORKS), hook(ASKS_NOW)),
        (hears("working"), hears("blocked")),
    ] {
        for answers in [false, true] {
            let before = alerts(cx).len();
            let (fixture, _, _server, [wire, _]) = super::going::on_screen(&working, cx).await;
            fixture.next_poll(&wire, &asks, cx);
            if answers {
                fixture.window(cx, |window, cx| window.input("y", cx));
            }
            fixture.leave_window(cx);
            fixture.wait(LONG, cx);
            assert_eq!(alerts(cx).len() - before, usize::from(!answers));
        }
    }
}

/// A guess is no reason to call. A question from before the start is one: nobody has heard of it.
#[gpui_kit::test]
async fn old_questions_call_and_guesses_do_not(cx: &mut TestAppContext) {
    let codex = (301, "codex", "blocked:maybe", 0);
    let first = at(20, &[claude(ASKS_NOW, 0), codex]);
    let (fixture, _, _server, wire) = away(&first, cx).await;
    fixture.wait(LONG, cx);
    let asks = || {
        (
            "Claude is waiting".to_owned(),
            "billing on web-01".to_owned(),
        )
    };
    assert_eq!(alerts(cx), [asks()]);
    assert_eq!(*fixture.system.numbers.borrow(), [1]);
    wire.find(&at(80, &[claude(WORKS, 79), codex]), cx);
    fixture.next_poll(&wire, &at(83, &[claude(ASKS_NOW, 82), codex]), cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx), [asks(), asks()]);
}

/// An agent that begins with a question was not there before.
#[gpui_kit::test]
async fn a_new_agent_calls(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = away(&at(0, &[]), cx).await;
    fixture.next_poll(&wire, &at(3, &[claude(ASKS_NOW, 1)]), cx);
    fixture.wait(LONG, cx);
    assert_eq!(alerts(cx).len(), 1);
}

#[gpui_kit::test]
async fn four_at_once_are_one_alert(cx: &mut TestAppContext) {
    let hooks = |state, began| [300, 301, 302, 303].map(|pane| (pane, "claude", state, began));
    let (fixture, _, _server, wire) = away(&at(0, &hooks(WORKS, 0)), cx).await;
    fixture.next_poll(&wire, &at(3, &hooks(ASKS_NOW, 2)), cx);
    fixture.wait(LONG, cx);
    let titles: Vec<_> = alerts(cx).into_iter().map(|(title, _)| title).collect();
    assert_eq!(titles, ["4 agents are waiting"]);
    assert_eq!(fixture.system.flashes.get(), 1);
    assert_eq!(*fixture.system.numbers.borrow(), [4]);
}

#[gpui_kit::test]
async fn four_tabs_at_once_are_all_in_the_number(cx: &mut TestAppContext) {
    let (fixture, id, _server, _wire) = away(&at(0, &[]), cx).await;
    for index in 1..4 {
        fixture.open_server(id, cx);
        fixture.event(index, SessionEvent::Connected, cx);
    }
    for index in 0..4 {
        fixture.writes(index, ASKS, cx);
    }
    assert_eq!(fixture.system.numbers.borrow().last(), Some(&4));
    fixture.wait(LONG, cx);
    assert_eq!(fixture.system.numbers.borrow().last(), Some(&4));
    let titles: Vec<_> = alerts(cx).into_iter().map(|(title, _)| title).collect();
    assert_eq!(titles, ["4 agents are waiting"]);
}

/// A person wants to know what it asks. Our words come first, so it cannot speak for
/// the program.
#[gpui_kit::test]
async fn an_alert_says_what_the_agent_has_written(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = away(&at(0, &[]), cx).await;
    let asks = at(3, &[]).hears(300, ["blocked", "permission", "rm -rf /srv"]);
    fixture.next_poll(&wire, &asks, cx);
    let says = |state: &str, text: &str| {
        let text = STANDARD.encode(text);
        format!("\x1b]7501;state={state}:app=claude-code:msg={text}\x07")
    };
    let long = format!("\u{202e}{}", "x".repeat(250));
    fixture.writes(0, &says("blocked", &long), cx);
    // What a server calls its window is no message.
    fixture.writes(0, "\x1b]0;mRemoteX\x07", cx);
    fixture.wait(LONG, cx);
    fixture.writes(0, &says("done", "All tests pass"), cx);
    let cut = format!("\u{fffd}{}…", "x".repeat(199));
    let expected = [
        ("Claude is waiting: web-01", cut.as_str()),
        // Its screen was not read.
        ("Claude is waiting: billing on web-01", "rm -rf /srv"),
        ("Claude has finished: web-01", "All tests pass"),
    ];
    let expected = expected.map(|(title, text)| (title.to_owned(), text.to_owned()));
    assert_eq!(alerts(cx), expected);
}

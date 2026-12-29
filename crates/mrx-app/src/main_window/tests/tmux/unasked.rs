//! Windows that come by themselves, and the keys that were meant for what is behind them.

use std::cell::RefCell;

use gpui_kit::test::TestEventExt as _;
use mrx_ssh::{LoginQuestion, ServerPrompt};

use super::again::LONG;
use super::choosing::{choosing, two};
use super::creating::creating;
use super::ending::said;
use super::*;
use crate::double_click::let_time_pass;

/// A window, and how often Tab goes from its first control to the button that says "yes".
const WINDOWS: [(&str, usize); 5] = [
    ("the list", 2),
    ("the key", 1),
    ("the consent", 1),
    ("the new session", 3),
    ("the login", 2),
];

type Show = Box<dyn Fn(&Fixture, &mut TestAppContext)>;

struct Unasked {
    fixture: Fixture,
    show: Show,
    /// Whether the user has said "yes".
    agreed: Box<dyn Fn() -> bool>,
    _server: TcpListener,
}

/// The user types in a terminal, and `show` brings the window.
async fn before(what: &str, cx: &mut TestAppContext) -> Unasked {
    let has_poll = |wire: &Wire| {
        let wire = wire.clone();
        Box::new(move || wire.polls() == 1) as Box<dyn Fn() -> bool>
    };
    match what {
        "the list" => {
            let (fixture, _, server, wire) = choosing(cx).await;
            Unasked {
                fixture,
                agreed: has_poll(&wire),
                show: Box::new(move |fixture, cx| {
                    wire.find(&two(), cx);
                    fixture.look_twice(cx);
                }),
                _server: server,
            }
        }
        "the consent" => {
            let (fixture, _, server, wire) = opened(cx).await;
            fixture.event(0, SessionEvent::LoggedIn, cx);
            Unasked {
                fixture,
                agreed: has_poll(&wire),
                show: Box::new(move |_, cx| {
                    let ends = Tmux {
                        destroy_unattached: "on",
                        ..two()
                    };
                    wire.find(&ends, cx);
                }),
                _server: server,
            }
        }
        "the new session" => {
            let (fixture, _, server, wire) = creating(cx).await;
            Unasked {
                fixture,
                agreed: has_poll(&wire),
                show: Box::new(move |fixture, cx| {
                    wire.say(&said("~NOFOLDER\n", ""), cx);
                    fixture.look_twice(cx);
                }),
                _server: server,
            }
        }
        "the key" => {
            let (fixture, _, server, _) = opened(cx).await;
            let answer: Rc<RefCell<Option<oneshot::Receiver<bool>>>> = Rc::default();
            let asked = answer.clone();
            Unasked {
                fixture,
                agreed: Box::new(move || {
                    let mut answer = answer.borrow_mut();
                    answer.as_mut().unwrap().try_recv() == Ok(true)
                }),
                show: Box::new(move |fixture, cx| {
                    *asked.borrow_mut() = Some(fixture.ask("SHA256:A", cx));
                }),
                _server: server,
            }
        }
        _ => {
            // It connects again without a person.
            let (fixture, _, server, _) = shown(cx).await;
            fixture.lose(0, cx);
            fixture.wait(LONG, cx);
            let answer = Rc::new(RefCell::new(None));
            let asked = answer.clone();
            Unasked {
                fixture,
                agreed: Box::new(move || {
                    let mut answer: std::cell::RefMut<'_, Option<oneshot::Receiver<_>>> =
                        answer.borrow_mut();
                    matches!(answer.as_mut().unwrap().try_recv(), Ok(Some(_)))
                }),
                show: Box::new(move |fixture, cx| {
                    let question = LoginQuestion::Server {
                        host: HostId::new("127.0.0.1", 22),
                        name: String::new(),
                        instructions: String::new(),
                        prompts: vec![ServerPrompt {
                            text: "Press Enter: ".into(),
                            echo: true,
                        }],
                    };
                    *asked.borrow_mut() = Some(fixture.login_asks(0, question, cx));
                }),
                _server: server,
            }
        }
    }
}

/// The time counts when the key goes down, and not when it comes up.
#[gpui_kit::test]
async fn a_key_from_before_a_pause_says_nothing(cx: &mut TestAppContext) {
    for (what, tabs) in WINDOWS {
        for key in ["enter", "space"] {
            let window = before(what, cx).await;
            let fixture = &window.fixture;
            (window.show)(fixture, cx);
            let go = |cx: &mut TestAppContext| (0..tabs).for_each(|_| fixture.press("tab", cx));
            go(cx);
            fixture.window(cx, |window, cx| window.key_down(key, false, cx));
            let_time_pass();
            fixture.window(cx, |window, cx| window.key_up(key, cx));
            assert!(fixture.has_dialog(cx), "{what}, {key}");
            assert!(!(window.agreed)(), "{what}, {key}");
            // Those keys were for the terminal, and these are for the window.
            go(cx);
            fixture.press(key, cx);
            assert!(!fixture.has_dialog(cx), "{what}, {key}");
            assert!((window.agreed)(), "{what}, {key}");
        }
    }
}

/// Windows waits for half a second or more before a key that is held comes again.
#[gpui_kit::test]
async fn a_key_held_since_before_the_window_says_nothing(cx: &mut TestAppContext) {
    for (what, _) in WINDOWS {
        for key in ["escape", "enter", "space"] {
            let window = before(what, cx).await;
            let fixture = &window.fixture;
            fixture.window(cx, |window, cx| window.key_down(key, false, cx));
            (window.show)(fixture, cx);
            let_time_pass();
            for _ in 0..3 {
                fixture.window(cx, |window, cx| window.key_down(key, true, cx));
            }
            fixture.window(cx, |window, cx| window.key_up(key, cx));
            assert!(fixture.has_dialog(cx), "{what}, {key}");
            assert!(!(window.agreed)(), "{what}, {key}");
            fixture.press("escape", cx);
            assert!(!fixture.has_dialog(cx), "{what}, {key}");
            assert!(!(window.agreed)(), "{what}, {key}");
        }
    }
}

/// The user has asked for this one, so "no" is quick, and only "yes" needs a press of its own.
#[gpui_kit::test]
async fn a_deletion_needs_a_new_press(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "web-01", cx);
    for key in ["enter", "space"] {
        fixture.select("web-01", cx);
        fixture.press("delete", cx);
        fixture.press("tab", cx);
        fixture.window(cx, |window, cx| window.key_down(key, false, cx));
        let_time_pass();
        fixture.window(cx, |window, cx| window.key_up(key, cx));
        assert!(
            fixture.has_dialog(cx) && fixture.has_row("web-01", cx),
            "{key}"
        );
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx), "{key}");
    }
    fixture.press("delete", cx);
    let_time_pass();
    fixture.press("tab", cx);
    fixture.press("enter", cx);
    assert!(!fixture.has_row("web-01", cx));
}

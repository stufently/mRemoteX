//! The windows with a button that says "yes", for the tests of `double_click.rs`.

use std::cell::RefCell;

use gpui_kit::ElementId;
use mrx_ssh::{LoginQuestion, ServerPrompt};

use super::again::SECOND;
use super::choosing::{choosing, two};
use super::creating::creating;
use super::ending::said;
use super::*;

/// The windows that come by themselves, and how often Tab goes from the first control to the button
/// that says "yes".
pub const UNASKED: [(&str, usize); 5] = [
    ("the list", 2),
    ("the key", 1),
    ("the consent", 1),
    ("the new session", 3),
    ("the login", 2),
];

/// Those that the user has just asked for.
pub const ASKED: [(&str, usize); 3] = [
    ("the deletion", 1),
    ("the wanted session", 3),
    ("the login of a person", 2),
];

pub fn yes(what: &str) -> ElementId {
    match what {
        "the list" => ("session-choice", 0_usize).into(),
        "the key" => "key-trust".into(),
        "the consent" => "tmux-agree".into(),
        "the new session" | "the wanted session" => "session-create".into(),
        "the deletion" => "delete-agree".into(),
        _ => "login-submit".into(),
    }
}

type Show = Box<dyn Fn(&Fixture, &mut TestAppContext)>;

type Agreed = Box<dyn Fn(&Fixture, &mut TestAppContext) -> bool>;

pub struct Before {
    pub fixture: Fixture,
    show: Show,
    /// Whether the user has said "yes".
    agreed: Agreed,
    /// Nobody waits for the answer to the question about a key any more.
    pub leave: Box<dyn Fn()>,
    _server: Option<TcpListener>,
}

impl Before {
    pub fn show(&self, cx: &mut TestAppContext) {
        (self.show)(&self.fixture, cx);
    }

    pub fn agreed(&self, cx: &mut TestAppContext) -> bool {
        (self.agreed)(&self.fixture, cx)
    }
}

/// `show` brings the window.
pub async fn before(what: &str, cx: &mut TestAppContext) -> Before {
    let has_poll = |wire: &Wire| {
        let wire = wire.clone();
        Box::new(move |_: &Fixture, _: &mut TestAppContext| wire.polls() == 1) as Agreed
    };
    match what {
        "the list" => {
            let (fixture, _, server, wire) = choosing(cx).await;
            Before {
                fixture,
                agreed: has_poll(&wire),
                show: Box::new(move |fixture, cx| {
                    wire.find(&two(), cx);
                    fixture.look_twice(cx);
                }),
                leave: Box::new(|| ()),
                _server: Some(server),
            }
        }
        "the consent" => {
            let (fixture, _, server, wire) = opened(cx).await;
            fixture.event(0, SessionEvent::LoggedIn, cx);
            Before {
                fixture,
                agreed: has_poll(&wire),
                show: Box::new(move |_, cx| {
                    let ends = Tmux {
                        destroy_unattached: "on",
                        ..two()
                    };
                    wire.find(&ends, cx);
                }),
                leave: Box::new(|| ()),
                _server: Some(server),
            }
        }
        "the new session" => {
            let (fixture, _, server, wire) = creating(cx).await;
            Before {
                fixture,
                agreed: has_poll(&wire),
                show: Box::new(move |fixture, cx| {
                    wire.say(&said("~NOFOLDER\n", ""), cx);
                    fixture.look_twice(cx);
                }),
                leave: Box::new(|| ()),
                _server: Some(server),
            }
        }
        "the key" => {
            let (fixture, _, server, _) = opened(cx).await;
            let answer: Rc<RefCell<Option<oneshot::Receiver<bool>>>> = Rc::default();
            let (asked, left) = (answer.clone(), answer.clone());
            Before {
                fixture,
                agreed: Box::new(move |_, _| {
                    let mut answer = answer.borrow_mut();
                    answer.as_mut().unwrap().try_recv() == Ok(true)
                }),
                show: Box::new(move |fixture, cx| {
                    *asked.borrow_mut() = Some(fixture.ask("SHA256:A", cx));
                }),
                leave: Box::new(move || drop(left.take())),
                _server: Some(server),
            }
        }
        "the deletion" => {
            let fixture = Fixture::new(cx).await;
            fixture.server(None, "web-01", cx);
            Before {
                fixture,
                agreed: Box::new(|fixture, cx| !fixture.has_row("web-01", cx)),
                show: Box::new(|fixture, cx| {
                    fixture.select("web-01", cx);
                    fixture.press("delete", cx);
                }),
                leave: Box::new(|| ()),
                _server: None,
            }
        }
        "the wanted session" => {
            let fixture = Fixture::new(cx).await;
            let (server, port) = silent_server();
            fixture.here(None, "web-01", port, cx);
            Before {
                fixture,
                agreed: Box::new(|fixture, cx| fixture.tabs(cx) == 1),
                show: Box::new(|fixture, cx| fixture.new_session("billing", "~", cx)),
                leave: Box::new(|| ()),
                _server: Some(server),
            }
        }
        _ => {
            let (fixture, server) = match what {
                "the login" => {
                    // It connects again without a person.
                    let (fixture, _, server, _) = shown(cx).await;
                    fixture.lose(0, cx);
                    fixture.wait(SECOND, cx);
                    (fixture, server)
                }
                _ => {
                    let (fixture, _, server, _) = opened(cx).await;
                    (fixture, server)
                }
            };
            let answer = Rc::new(RefCell::new(None));
            let asked = answer.clone();
            Before {
                fixture,
                agreed: Box::new(move |_, _| {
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
                leave: Box::new(|| ()),
                _server: Some(server),
            }
        }
    }
}

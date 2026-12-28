//! Questions of a tab that connects by itself, while the user works in another one.

use gpui_kit::component::ActiveTheme as _;

use super::super::asking::{is_waiting, password};
use super::again::SECOND;
use super::*;
use crate::double_click::{let_pass, let_time_pass};

const WAITS: &str = "Waiting for your answer…";

/// A shell in the first tab, and a lost session in the second one that connects again. The
/// user is in the first one.
async fn working(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let shell = fixture.shell(id, cx);
    fixture.open_session(id, billing(port), cx);
    fixture.lose(1, cx);
    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    fixture.wait(SECOND, cx);
    assert_eq!(fixture.state(1, cx), "connecting");
    (fixture, id, server, shell)
}

impl Fixture {
    /// The second tab asks about the key of its server, or before its session can end.
    fn asks_to_agree(
        &self,
        what: &str,
        cx: &mut TestAppContext,
    ) -> Option<oneshot::Receiver<bool>> {
        if what == "new key" {
            return Some(self.update(cx, |main, _, _| {
                let tab = main.tabs.iter().nth(1).unwrap().id;
                main.prompt.of_tab(tab).ask(HostKeyQuestion {
                    host: HostId::new("web-01", 22),
                    algorithm: "ssh-ed25519".into(),
                    fingerprint: "SHA256:A".into(),
                })
            }));
        }
        let wire = self.wire(1, cx);
        self.event(1, SessionEvent::LoggedIn, cx);
        let asks = Tmux {
            destroy_unattached: "on",
            ..Tmux::new(&[(3, "billing")])
        };
        wire.find(&asks, cx);
        None
    }

    fn go_to(&self, index: usize, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| main.select_tab(index, window, cx));
        self.frame(cx);
    }
}

#[gpui_kit::test]
async fn a_question_leaves_the_keyboard_to_the_other_tab(cx: &mut TestAppContext) {
    for what in ["password", "new key", "consent", "changed key"] {
        let (fixture, _, _server, shell) = working(cx).await;
        let (mut answer, mut trust) = (None, None);
        match what {
            "password" => answer = Some(fixture.login_asks(1, password(false), cx)),
            "new key" | "consent" => trust = fixture.asks_to_agree(what, cx),
            _ => {
                let (old, new) = ("SHA256:A".into(), "SHA256:B".into());
                let error = SshError::HostKeyChanged { old, new };
                fixture.event(1, SessionEvent::Failed(error), cx);
            }
        }
        fixture.wait(QUESTION_TICK * 2, cx);
        assert!(!fixture.has_dialog(cx), "{what}");
        fixture.press("x", cx);
        assert_eq!(shell.sent(), "x", "{what}");
        if what != "changed key" {
            assert_eq!(fixture.says(1, cx), WAITS, "{what}");
            // All that the bar shows of a tab that is not on the screen.
            fixture.update(cx, |main, _, cx| {
                let tab = main.tabs.iter().nth(1).unwrap();
                assert_eq!(main.state_color(tab, cx), cx.theme().info, "{what}");
            });
        }
        fixture.go_to(1, cx);
        assert!(fixture.has_dialog(cx), "{what}");
        // Now it stays until somebody has answered.
        fixture.go_to(0, cx);
        fixture.wait(QUESTION_TICK * 2, cx);
        assert!(fixture.has_dialog(cx), "{what}");
        assert!(answer.iter_mut().all(is_waiting) && trust.iter_mut().all(no_answer));
    }
}

/// The question was already on its way to the window.
#[gpui_kit::test]
async fn a_closed_tab_asks_nothing(cx: &mut TestAppContext) {
    let (fixture, _, _server, shell) = working(cx).await;
    let mut answer = fixture.update(cx, |main, window, cx| {
        let prompt = main.prompt.of_tab(main.tabs.iter().nth(1).unwrap().id);
        main.close_tab(1, window, cx);
        prompt.ask(HostKeyQuestion {
            host: HostId::new("web-01", 22),
            algorithm: "ssh-ed25519".into(),
            fingerprint: "SHA256:A".into(),
        })
    });
    fixture.frame(cx);
    assert!(!fixture.has_dialog(cx));
    assert!(!no_answer(&mut answer), "the session need not wait");
    fixture.press("x", cx);
    assert_eq!(shell.sent(), "x");
}

#[gpui_kit::test]
async fn a_hidden_question_does_not_hold_the_next_one(cx: &mut TestAppContext) {
    let (fixture, _, _server, _shell) = working(cx).await;
    let _hidden = fixture.login_asks(1, password(false), cx);
    let (_other, port) = silent_server();
    let other = fixture.here(None, "web-02", port, cx);
    fixture.open_server(other, cx);
    let _answer = fixture.login_asks(2, password(false), cx);
    assert!(fixture.texts(cx).contains("Tab 3: web-02"));
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
}

/// Tab for the rest of a name goes to the other button, and Enter would press it.
#[gpui_kit::test]
async fn half_a_command_does_not_agree(cx: &mut TestAppContext) {
    for what in ["new key", "consent"] {
        let (fixture, _, _server, _shell) = working(cx).await;
        fixture.go_to(1, cx);
        let _answer = fixture.asks_to_agree(what, cx);
        fixture.wait(QUESTION_TICK, cx);
        assert!(fixture.has_dialog(cx), "{what}");
        for key in ["l", "s", "tab", "enter"] {
            fixture.press(key, cx);
            let_pass(Duration::from_millis(400));
        }
        assert!(fixture.has_dialog(cx), "{what}");
        let_time_pass();
        fixture.press("enter", cx);
        assert!(!fixture.has_dialog(cx), "{what}: a person has agreed");
    }
}

/// The user types into the tab that is coming back, and goes on when the question appears.
#[gpui_kit::test]
async fn half_a_command_is_no_password(cx: &mut TestAppContext) {
    // Keys can come before the rest of the text.
    for (keys, texts) in [(0, &["rm ", "-r ", "old"][..]), (3, &["old"])] {
        let (fixture, _, _server, _shell) = working(cx).await;
        fixture.go_to(1, cx);
        let mut answer = fixture.login_asks(1, password(false), cx);
        for _ in 0..keys {
            fixture.press("left", cx);
            let_pass(Duration::from_millis(300));
        }
        for text in texts {
            fixture.window(cx, |window, cx| window.input(text, cx));
            let_pass(Duration::from_millis(400));
        }
        fixture.press("enter", cx);
        assert!(is_waiting(&mut answer), "after {keys} keys");
        let_time_pass();
        fixture.press("enter", cx);
        assert!(is_waiting(&mut answer), "nothing of it is left");
        fixture.type_into("login-answer", "s3cret", cx);
        fixture.press("enter", cx);
        let answers = super::super::asking::answer_of(&mut answer);
        assert_eq!(answers, Some(vec!["s3cret".to_owned()]));
    }
}

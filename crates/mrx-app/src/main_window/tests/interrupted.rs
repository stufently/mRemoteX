//! A login that ends while somebody types its password.

use mrx_core::Command;
use mrx_ssh::LoginQuestion;

use super::asking::{connecting, password};
use super::line::Line;
use super::*;

/// Another tab is connected and active, and the first one asks for its password.
async fn typing_next_to_a_shell(
    cx: &mut TestAppContext,
) -> (Fixture, Line, TcpListener, impl Sized + use<>) {
    let (fixture, id, server) = connecting(cx).await;
    let line = fixture.open_server(id, cx);
    fixture.event(1, SessionEvent::Connected, cx);
    fixture.press("x", cx);
    assert_eq!(line.take(), "x", "the keyboard is there");
    let answer = fixture.login_asks(0, password(false), cx);
    (fixture, line, server, answer)
}

/// In the field of the question.
fn typed(fixture: &Fixture, cx: &TestAppContext) -> String {
    let text = fixture.main.read_with(cx, |main, cx| {
        let (_, dialog) = main.login_dialog.as_ref()?;
        Some(dialog.typed(cx))
    });
    text.expect("no question")
}

#[gpui_kit::test]
async fn the_rest_of_a_password_goes_nowhere(cx: &mut TestAppContext) {
    let (fixture, line, _server, _answer) = typing_next_to_a_shell(cx).await;
    fixture.window(cx, |window, cx| window.input("s3", cx));
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    let rest = |cx: &mut TestAppContext| {
        fixture.window(cx, |window, cx| window.input("cret", cx));
        for key in ["a", "space", "enter", "ctrl-tab"] {
            crate::double_click::let_time_pass();
            fixture.press(key, cx);
        }
        assert_eq!(line.take(), "", "typed into the shell of another server");
    };
    rest(cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::LOGIN_ENDED), "{texts}");
    assert!(!texts.contains("cret"));
    for gone in ["login-answer", "login-save", "login-submit", "login-cancel"] {
        assert!(!fixture.has(gone, cx), "{gone}");
    }
    // Another change in the window does not take the keyboard either.
    fixture.update(cx, |main, window, cx| main.show_active(window, cx));
    rest(cx);

    fixture.choose("login-close", cx);
    assert!(!fixture.has_dialog(cx));
    fixture.press("x", cx);
    assert_eq!(line.take(), "x");
}

/// It was typed, even if nothing is left of it.
#[gpui_kit::test]
async fn a_closed_tab_leaves_its_dialog(cx: &mut TestAppContext) {
    let (fixture, line, _server, _answer) = typing_next_to_a_shell(cx).await;
    fixture.window(cx, |window, cx| window.input("s", cx));
    fixture.press("backspace", cx);
    fixture.update(cx, |main, window, cx| main.close_tab(0, window, cx));
    fixture.window(cx, |window, cx| window.input("s3cret", cx));
    assert_eq!(line.take(), "");
    assert!(fixture.texts(cx).contains(strings::LOGIN_ENDED));
    fixture.choose("login-close", cx);
    fixture.press("x", cx);
    assert_eq!(line.take(), "x");
}

#[gpui_kit::test]
async fn the_next_question_does_not_come_under_the_fingers(cx: &mut TestAppContext) {
    let (fixture, line, _server, _answer) = typing_next_to_a_shell(cx).await;
    let id = fixture.here(None, "web-02", 1, cx);
    fixture.open_server(id, cx);
    let _next = fixture.login_asks(2, password(false), cx);
    let mut key = fixture.ask("SHA256:A", cx);
    // Nothing is typed yet, but it can begin at this moment.
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::LOGIN_ENDED) && texts.contains("Tab 1"));
    assert!(!fixture.has("login-answer", cx) && !fixture.has("key-trust", cx));
    fixture.window(cx, |window, cx| window.input("s3cret", cx));
    crate::double_click::let_time_pass();
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    fixture.click("login-close", cx);
    assert!(fixture.has("key-trust", cx) && no_answer(&mut key));
    crate::double_click::let_time_pass();
    fixture.press("escape", cx);
    assert!(fixture.texts(cx).contains("Tab 3: web-02"));
    assert_eq!(typed(&fixture, cx), "");
    assert_eq!(line.take(), "");
}

/// The keyboard waits for the dialog, and then it goes to the tab that is active by now.
#[gpui_kit::test]
async fn another_tab_becomes_active_behind_the_dialog(cx: &mut TestAppContext) {
    let (fixture, line, _server, _answer) = typing_next_to_a_shell(cx).await;
    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    fixture.window(cx, |window, cx| window.input("s3cret", cx));
    assert_eq!(typed(&fixture, cx), "s3cret");
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.choose("login-close", cx);
    fixture.press_enter_later(cx);
    assert_eq!(line.take(), "");
    assert_eq!(fixture.state(0, cx), "connecting");
}

/// An Enter for the question must not run what stands in the shell behind it.
#[gpui_kit::test]
async fn a_question_about_a_key_takes_the_keyboard_with_it(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    let line = fixture.open_server(id, cx);
    fixture.event(1, SessionEvent::Connected, cx);
    let _answer = fixture.ask("SHA256:A", cx);
    fixture.press_enter_later(cx);
    fixture.press("x", cx);
    assert_eq!(line.take(), "x", "it is answered");
    drop(fixture.ask("SHA256:A", cx));
    assert!(fixture.has_dialog(cx));
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(!fixture.has_dialog(cx));
    fixture.press("enter", cx);
    assert_eq!(line.take(), "");
}

#[gpui_kit::test]
async fn every_question_names_the_user(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let questions = [
        password(false),
        LoginQuestion::Passphrase {
            path: "key".into(),
            retry: false,
        },
        LoginQuestion::Server {
            host: HostId::new("127.0.0.1", 22),
            name: String::new(),
            instructions: String::new(),
            prompts: Vec::new(),
        },
    ];
    for question in questions {
        let _answer = fixture.login_asks(0, question, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains("admin at 127.0.0.1"), "{texts}");
        fixture.press("escape", cx);
    }
}

#[gpui_kit::test]
async fn a_new_session_does_not_keep_the_old_title(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    let show = |text: &str, cx: &mut TestAppContext| {
        fixture.update(cx, |main, _, _| main.tabs.active_tab().unwrap().show(text));
    };
    show("\x1b]0;root@old\x07", cx);
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    assert_eq!(fixture.titles(cx), ["web-01 — root@old"]);
    let name = "web-02".to_owned();
    fixture.run(Command::Rename { id, name }, cx);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.titles(cx), ["web-02"]);
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.titles(cx), ["web-02"]);
}

#[gpui_kit::test]
async fn a_question_ends_with_its_login(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let _answer = fixture.login_asks(0, password(false), cx);
    assert!(fixture.has_dialog(cx));
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    assert!(!fixture.has("login-answer", cx));
    fixture.click("login-close", cx);
    assert!(fixture.has_dialog(cx), "too fast to have been read");
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
    // The next Enter is for the terminal again.
    fixture.press_enter_later(cx);
    assert_eq!(fixture.state(0, cx), "connecting");

    // The session does not wait any more, before anybody has told the window why.
    let answer = fixture.login_asks(0, password(false), cx);
    assert!(fixture.has_dialog(cx));
    drop(answer);
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(fixture.has("login-ended", cx));
}

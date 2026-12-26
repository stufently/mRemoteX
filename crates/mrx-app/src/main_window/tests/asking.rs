//! The questions of logins.

use mrx_core::{NodeId, SecretKind};
use mrx_ssh::{LoginPrompt as _, LoginQuestion, Refused, ServerPrompt};
use secrecy::{ExposeSecret as _, SecretString};

use super::*;

type Answer = oneshot::Receiver<Option<Vec<SecretString>>>;

pub fn password(retry: bool) -> LoginQuestion {
    LoginQuestion::Password {
        host: HostId::new("127.0.0.1", 22),
        user: "admin".into(),
        retry,
    }
}

fn code() -> LoginQuestion {
    let prompt = |text: &str, echo| ServerPrompt {
        text: text.into(),
        echo,
    };
    LoginQuestion::Server {
        host: HostId::new("127.0.0.1", 22),
        name: "Second step".into(),
        instructions: String::new(),
        prompts: vec![
            prompt("Name of the device: ", true),
            prompt("Password: ", false),
        ],
    }
}

pub fn answer_of(answer: &mut Answer) -> Option<Vec<String>> {
    let answers = answer.try_recv().expect("no answer");
    let open = |answer: SecretString| answer.expose_secret().to_owned();
    answers.map(|answers| answers.into_iter().map(open).collect())
}

fn is_waiting(answer: &mut Answer) -> bool {
    matches!(answer.try_recv(), Err(oneshot::error::TryRecvError::Empty))
}

impl Fixture {
    /// As the session of this tab does it.
    pub fn login_asks(
        &self,
        index: usize,
        question: LoginQuestion,
        cx: &mut TestAppContext,
    ) -> Answer {
        let answer = self.update(cx, |main, _, _| {
            let tab = main.tabs.iter().nth(index).unwrap();
            tab.login.as_ref().unwrap().prompt.ask(question)
        });
        self.frame(cx);
        answer
    }

    pub fn refused(&self, what: Refused<'_>, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| {
            let tab = main.tabs.active_tab().unwrap();
            tab.login.as_ref().unwrap().prompt.refused(what);
        });
    }

    pub fn saved_secret(
        &self,
        id: NodeId,
        kind: SecretKind,
        cx: &mut TestAppContext,
    ) -> Option<String> {
        self.document(cx, |document| {
            let own = &document.tree.get(id).unwrap().own;
            let source = match kind {
                SecretKind::Password => own.password,
                SecretKind::Passphrase => own.passphrase,
            };
            let Some(mrx_core::SecretSource::Saved(id)) = source else {
                return None;
            };
            let secret = document.secrets.get(id)?;
            Some(secret.expose_secret().to_owned())
        })
    }
}

/// A tab that has just begun to connect to this server.
pub async fn connecting(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    fixture.attach(0, cx);
    (fixture, id, server)
}

#[gpui_kit::test]
async fn an_answer_goes_to_the_login_that_has_asked(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    for name in ["web-01", "web-02", "web-03"] {
        fixture.here(None, name, port, cx);
        fixture.double_click_row(name, cx);
    }
    for index in 0..3 {
        fixture.attach(index, cx);
    }
    let mut answers = [0, 1, 2].map(|index| fixture.login_asks(index, password(false), cx));
    let texts = fixture.texts(cx);
    assert!(texts.contains("Tab 1: web-01"), "{texts}");
    assert!(!texts.contains("Tab 2"), "one at a time: {texts}");
    fixture.type_into("login-answer", "first", cx);
    fixture.choose("login-submit", cx);
    assert_eq!(answer_of(&mut answers[0]), Some(vec!["first".into()]));
    assert!(is_waiting(&mut answers[1]) && is_waiting(&mut answers[2]));

    assert!(fixture.texts(cx).contains("Tab 2: web-02"));
    // What comes too fast was typed for the last one.
    fixture.window(cx, |window, cx| window.input("x", cx));
    fixture.press("enter", cx);
    fixture.click("login-submit", cx);
    assert!(is_waiting(&mut answers[1]));
    // Closing the question ends this login only.
    fixture.press("escape", cx);
    assert_eq!(answer_of(&mut answers[1]), None);
    assert!(is_waiting(&mut answers[2]));

    // The question goes with its tab.
    assert!(fixture.texts(cx).contains("Tab 3: web-03"));
    let mut again = fixture.login_asks(0, password(true), cx);
    fixture.update(cx, |main, window, cx| main.close_tab(2, window, cx));
    assert!(answers[2].try_recv().is_err());
    // The questions of the others stay.
    let texts = fixture.texts(cx);
    assert!(texts.contains("Tab 1: web-01"), "{texts}");
    assert!(is_waiting(&mut again));
}

#[gpui_kit::test]
async fn a_question_goes_away_when_its_login_ends(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let _answer = fixture.login_asks(0, password(false), cx);
    assert!(fixture.has_dialog(cx));
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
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
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_one_time_code_is_never_offered_for_saving(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    let mut answer = fixture.login_asks(0, code(), cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::SERVER_WRITES), "{texts}");
    assert!(texts.contains("Second step") && texts.contains("Name of the device:"));
    assert!(
        !fixture.has("login-save", cx),
        "even if it says \"Password\""
    );
    fixture.window(cx, |window, cx| window.input("phone", cx));
    crate::double_click::let_time_pass();
    // To the second field, and from there to the server.
    fixture.press("enter", cx);
    assert!(is_waiting(&mut answer));
    fixture.window(cx, |window, cx| window.input("123456", cx));
    assert!(!fixture.texts(cx).contains("123456"));
    assert!(fixture.texts(cx).contains("phone"));
    fixture.press("enter", cx);
    let expected = vec!["phone".to_owned(), "123456".to_owned()];
    assert_eq!(answer_of(&mut answer), Some(expected));
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
}

/// What somebody types into another dialog must not end up in the question.
#[gpui_kit::test]
async fn a_question_waits_for_other_dialogs(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    fixture.click("settings", cx);
    let _answer = fixture.login_asks(0, password(false), cx);
    assert!(!fixture.has("login-answer", cx));
    fixture.press("escape", cx);
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(fixture.has("login-answer", cx));
    // And a question about a key waits for the login.
    let mut key = fixture.ask("SHA256:A", cx);
    assert!(!fixture.has("key-trust", cx));
    assert!(no_answer(&mut key));
    fixture.press("escape", cx);
    assert!(fixture.has("key-trust", cx));
}

//! What a login may save, and what its dialog does with keys and clicks that come too early.

use mrx_core::{AuthKind, NodeId, SecretKind};
use mrx_ssh::{LoginQuestion, Refused};

use super::asking::{answer_of, code, connecting, is_waiting, password};
use super::*;

fn passphrase(path: &str) -> LoginQuestion {
    LoginQuestion::Passphrase {
        path: path.into(),
        retry: false,
    }
}

/// A tab that connects to a server with these key files of its own.
async fn with_keys(keys: &[&str], cx: &mut TestAppContext) -> (Fixture, [NodeId; 2], TcpListener) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    let id = fixture.here(Some(folder), "web-01", port, cx);
    fixture.set(id, cx, |own| {
        own.auth = Some(AuthKind::KeyFile);
        own.key_files = Some(keys.iter().map(Into::into).collect());
    });
    fixture.open_server(id, cx);
    (fixture, [folder, id], server)
}

impl Fixture {
    fn save_answer(&self, text: &str, cx: &mut TestAppContext) {
        self.type_into("login-answer", text, cx);
        self.click("login-save", cx);
        self.choose("login-submit", cx);
    }
}

/// A saved passphrase is tried only on the first key.
#[gpui_kit::test]
async fn only_the_passphrase_of_the_first_key_is_saved(cx: &mut TestAppContext) {
    let (fixture, [_, id], _server) = with_keys(&["first", "second"], cx).await;
    // Nor is a password: this server is not asked with one.
    for question in [passphrase("second"), password(false)] {
        let _answer = fixture.login_asks(0, question, cx);
        assert!(fixture.has("login-answer", cx) && !fixture.has("login-save", cx));
        fixture.press("escape", cx);
    }
    let _answer = fixture.login_asks(0, passphrase("first"), cx);
    fixture.save_answer("phrase", cx);
    // This says nothing about the first one.
    fixture.refused(Refused::Passphrase("second".as_ref()), cx);
    fixture.event(0, SessionEvent::Connected, cx);
    let saved = fixture.saved_secret(id, SecretKind::Passphrase, cx);
    assert_eq!(saved.as_deref(), Some("phrase"));
}

/// The same path, but now the folder gives it, for all its servers.
#[gpui_kit::test]
async fn a_key_with_a_new_owner_gets_no_passphrase(cx: &mut TestAppContext) {
    let (fixture, [folder, id], _server) = with_keys(&["key"], cx).await;
    let _answer = fixture.login_asks(0, passphrase("key"), cx);
    fixture.save_answer("phrase", cx);
    fixture.set(folder, cx, |own| own.key_files = Some(vec!["key".into()]));
    fixture.set(id, cx, |own| own.key_files = None);
    fixture.event(0, SessionEvent::Connected, cx);
    let problem = fixture.problem(cx);
    assert_eq!(problem.as_deref(), Some(strings::PASSWORD_NOT_SAVED));
    let secrets = fixture.document(cx, |document| document.secrets.iter().count());
    assert_eq!(secrets, 0);
}

/// Otherwise the text would go into the field below, which can be shown while it is typed.
#[gpui_kit::test]
async fn an_early_enter_does_not_change_the_field(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let mut answer = fixture.login_asks(0, code(), cx);
    fixture.press("enter", cx);
    fixture.window(cx, |window, cx| window.input("phone", cx));
    fixture.press_enter_later(cx);
    fixture.window(cx, |window, cx| window.input("123456", cx));
    fixture.press("enter", cx);
    let expected = vec!["phone".to_owned(), "123456".to_owned()];
    assert_eq!(answer_of(&mut answer), Some(expected));
}

/// It would be a failed login, and some servers count them.
#[gpui_kit::test]
async fn an_empty_password_is_not_sent(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let mut answer = fixture.login_asks(0, password(false), cx);
    fixture.press_enter_later(cx);
    fixture.choose("login-submit", cx);
    assert!(is_waiting(&mut answer) && fixture.has_dialog(cx));
}

/// The click was for "Continue". Without the dialog the next keys go to the shell behind it.
#[gpui_kit::test]
async fn an_ended_login_needs_a_click_of_its_own(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let _answer = fixture.login_asks(0, password(false), cx);
    fixture.window(cx, |window, cx| window.input("s3cret", cx));
    crate::double_click::let_time_pass();
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    let typed = fixture.main.read_with(cx, |main, cx| {
        let (_, dialog) = main.login_dialog.as_ref().unwrap();
        dialog.typed(cx)
    });
    assert_eq!(typed, "", "nobody needs it any more");
    fixture.click("login-close", cx);
    assert!(fixture.has_dialog(cx));
    fixture.choose("login-close", cx);
    assert!(!fixture.has_dialog(cx));
}

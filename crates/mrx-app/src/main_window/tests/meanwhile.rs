//! What happens between the beginning of a login and the shell.

use gpui_kit::ClipboardItem;
use mrx_core::{AuthKind, Command, NodeId, SecretKind, SecretSource};
use mrx_ssh::LoginQuestion;

use super::asking::{connecting, password};
use super::*;

#[gpui_kit::test]
async fn nothing_is_typed_before_the_shell(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.set(id, cx, |own| own.login_command = Some("ls".into()));
    let line = fixture.open_server(id, cx);
    let early = |cx: &mut TestAppContext| {
        fixture.press("x", cx);
        fixture.press("enter", cx);
        fixture.window(cx, |window, cx| {
            window.input("ж", cx);
            cx.write_to_clipboard(ClipboardItem::new_string("rm".into()));
        });
        fixture.press("ctrl-shift-v", cx);
    };
    early(cx);
    assert_eq!(
        line.take(),
        "",
        "it would become a part of the login command"
    );
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(line.take(), "ls\r");
    early(cx);
    assert_eq!(line.take(), "x\rжrm");

    // The next session begins like the first one.
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    let line = fixture.attach(0, cx);
    early(cx);
    cx.write_to_clipboard(ClipboardItem::new_string("ls\nls\n".into()));
    fixture.press("ctrl-shift-v", cx);
    assert!(!fixture.has_dialog(cx), "nothing to confirm");
    assert_eq!(line.take(), "");
}

#[gpui_kit::test]
async fn a_password_that_was_changed_meanwhile_stays(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let password_of = |id, value: Option<&str>, cx: &mut TestAppContext| {
        let (kind, value) = (SecretKind::Password, value.map(Into::into));
        fixture.run(Command::SetSecret { id, kind, value }, cx);
    };
    type Case = (
        &'static str,
        Option<&'static str>,
        Option<&'static str>,
        bool,
    );
    let cases: [Case; 5] = [
        ("changed", Some("old"), Some("new"), false),
        ("removed", Some("old"), None, false),
        ("added", None, Some("new"), false),
        ("same", Some("old"), Some("typed"), true),
        ("untouched", Some("old"), Some("old"), true),
    ];
    for (index, (name, before, after, saved)) in cases.into_iter().enumerate() {
        let id: NodeId = fixture.here(None, name, port, cx);
        password_of(id, before, cx);
        fixture.open_server(id, cx);
        let _answer = fixture.login_asks(index, password(true), cx);
        fixture.type_into("login-answer", "typed", cx);
        fixture.click("login-save", cx);
        fixture.choose("login-submit", cx);
        if name != "untouched" {
            password_of(id, after, cx);
        }
        fixture.event(index, SessionEvent::Connected, cx);
        let now = fixture.saved_secret(id, SecretKind::Password, cx);
        let expected = if saved { Some("typed") } else { after };
        assert_eq!(now.as_deref(), expected, "{name}");
        let problem = (!saved).then_some(strings::PASSWORD_NOT_SAVED);
        assert_eq!(fixture.problem(cx).as_deref(), problem, "{name}");
    }
}

#[gpui_kit::test]
async fn a_server_that_shall_always_ask_gets_no_password(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    let _answer = fixture.login_asks(0, password(false), cx);
    fixture.type_into("login-answer", "typed", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    fixture.set(id, cx, |own| own.password = Some(SecretSource::Ask));
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
    let problem = fixture.problem(cx);
    assert_eq!(problem.as_deref(), Some(strings::PASSWORD_NOT_SAVED));
}

#[gpui_kit::test]
async fn a_passphrase_that_was_changed_meanwhile_stays(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    fixture.set(folder, cx, |own| {
        (own.auth, own.key_files) = (Some(AuthKind::KeyFile), Some(vec!["key".into()]));
    });
    let id = fixture.here(Some(folder), "web-01", port, cx);
    fixture.open_server(id, cx);
    let (path, retry) = ("key".into(), false);
    let _answer = fixture.login_asks(0, LoginQuestion::Passphrase { path, retry }, cx);
    fixture.type_into("login-answer", "typed", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    let (kind, value) = (SecretKind::Passphrase, Some("new".into()));
    let change = Command::SetSecret {
        id: folder,
        kind,
        value,
    };
    fixture.run(change, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    let saved = fixture.saved_secret(folder, kind, cx);
    assert_eq!(saved.as_deref(), Some("new"));
    let problem = fixture.problem(cx);
    assert_eq!(problem.as_deref(), Some(strings::PASSWORD_NOT_SAVED));
}

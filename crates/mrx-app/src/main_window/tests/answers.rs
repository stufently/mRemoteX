//! What is saved of the answers.

use mrx_core::{AuthKind, Command, NodeId, SecretKind};
use mrx_ssh::{LoginQuestion, Refused};

use super::asking::{answer_of, connecting, password};
use super::*;

#[gpui_kit::test]
async fn password_is_saved_only_after_the_server_took_it(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    let saved = |cx: &mut TestAppContext| fixture.saved_secret(id, SecretKind::Password, cx);
    let mut answer = fixture.login_asks(0, password(false), cx);
    fixture.window(cx, |window, cx| window.input("wrong", cx));
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    assert_eq!(answer_of(&mut answer), Some(vec!["wrong".into()]));
    assert!(!fixture.has_dialog(cx));
    assert_eq!(saved(cx), None, "nobody knows yet whether it is right");

    fixture.refused(Refused::Password { saved: false }, cx);
    let mut answer = fixture.login_asks(0, password(true), cx);
    assert!(fixture.texts(cx).contains(strings::WRONG_LAST_PASSWORD));
    fixture.type_into("login-answer", "s3cret", cx);
    // The box is off again: the new password was not meant with it.
    fixture.choose("login-submit", cx);
    assert_eq!(answer_of(&mut answer), Some(vec!["s3cret".into()]));
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(saved(cx), None);

    // The login fails after the answer.
    fixture.double_click_row("web-01", cx);
    fixture.attach(1, cx);
    let answer_and_save = |index, cx: &mut TestAppContext| {
        let answer = fixture.login_asks(index, password(false), cx);
        fixture.type_into("login-answer", "s3cret", cx);
        fixture.click("login-save", cx);
        fixture.choose("login-submit", cx);
        answer
    };
    let _answer = answer_and_save(1, cx);
    fixture.event(1, SessionEvent::Failed(SshError::AuthFailed), cx);
    assert_eq!(saved(cx), None);

    fixture.double_click_row("web-01", cx);
    fixture.attach(2, cx);
    let _answer = answer_and_save(2, cx);
    assert_eq!(saved(cx), None);
    fixture.event(2, SessionEvent::Connected, cx);
    assert_eq!(saved(cx).as_deref(), Some("s3cret"));
    assert_eq!(fixture.problem(cx), None);
}

/// The server took a key or something else after it had refused the password.
#[gpui_kit::test]
async fn a_refused_password_is_not_saved_after_another_login(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    let _answer = fixture.login_asks(0, password(false), cx);
    fixture.type_into("login-answer", "wrong", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    fixture.refused(Refused::Password { saved: false }, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
}

#[gpui_kit::test]
async fn password_is_not_saved_for_a_changed_server(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    type Change = fn(&Fixture, NodeId, NodeId, &mut TestAppContext);
    let changes: [Change; 4] = [
        |fixture, _, id, cx| {
            let host = "localhost".to_owned();
            fixture.run(Command::SetHost { id, host }, cx);
        },
        // The port of the folder counts for the server.
        |fixture, folder, _, cx| fixture.set(folder, cx, |own| own.port = Some(1)),
        |fixture, _, id, cx| fixture.set(id, cx, |own| own.user = Some("root".into())),
        |fixture, _, id, cx| {
            fixture.run(Command::Remove { id }, cx);
        },
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let name = ["address", "port", "user", "deleted"][index];
        let folder = fixture.folder(None, &format!("folder of {name}"), cx);
        fixture.set(folder, cx, |own| own.port = Some(port));
        let id = fixture.here(Some(folder), name, port, cx);
        fixture.set(id, cx, |own| own.port = None);
        fixture.open_server(id, cx);
        assert_eq!(fixture.problem(cx), None);
        let _answer = fixture.login_asks(index, password(false), cx);
        fixture.type_into("login-answer", "s3cret", cx);
        fixture.click("login-save", cx);
        fixture.choose("login-submit", cx);
        change(&fixture, folder, id, cx);
        fixture.event(index, SessionEvent::Connected, cx);
        assert_eq!(
            fixture.problem(cx).as_deref(),
            Some(strings::PASSWORD_NOT_SAVED),
            "{name}"
        );
        let secrets = fixture.document(cx, |document| document.secrets.iter().count());
        assert_eq!(secrets, 0, "{name}");
        assert_eq!(fixture.state(index, cx), "connected");
    }
}

#[gpui_kit::test]
async fn a_passphrase_is_saved_where_its_key_is(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    let key = std::path::PathBuf::from("keys/id_ed25519");
    fixture.set(folder, cx, |own| {
        (own.auth, own.key_files) = (Some(AuthKind::KeyFile), Some(vec![key.clone()]));
    });
    let id = fixture.here(Some(folder), "web-01", port, cx);
    let ask = |index, path: &str, cx: &mut TestAppContext| {
        fixture.open_server(id, cx);
        let (path, retry) = (path.into(), false);
        fixture.login_asks(index, LoginQuestion::Passphrase { path, retry }, cx)
    };
    let _answer = ask(0, "keys/id_ed25519", cx);
    let texts = fixture.texts(cx);
    let note = strings::passphrase_for_folder("EU");
    assert!(
        texts.contains(&note) && texts.contains("keys/id_ed25519"),
        "{texts}"
    );
    fixture.type_into("login-answer", "phrase", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    // Another key in its place meanwhile: the passphrase is not for it.
    fixture.set(folder, cx, |own| own.key_files = Some(vec!["other".into()]));
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(
        fixture.saved_secret(folder, SecretKind::Passphrase, cx),
        None
    );
    assert_eq!(
        fixture.problem(cx).as_deref(),
        Some(strings::PASSWORD_NOT_SAVED)
    );

    let _answer = ask(1, "other", cx);
    fixture.type_into("login-answer", "phrase", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    fixture.event(1, SessionEvent::Connected, cx);
    let saved = fixture.saved_secret(folder, SecretKind::Passphrase, cx);
    assert_eq!(saved.as_deref(), Some("phrase"));
    assert_eq!(fixture.saved_secret(id, SecretKind::Passphrase, cx), None);
    // A key that is not the one of the settings: nobody could use what is saved.
    let _answer = ask(2, "third", cx);
    assert!(!fixture.has("login-save", cx));
}

/// The password of the folder stays: other servers use it.
#[gpui_kit::test]
async fn an_inherited_password_is_replaced_for_this_server_only(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    fixture.save_password(folder, "of the folder", cx);
    let id = fixture.here(Some(folder), "web-01", port, cx);
    fixture.open_server(id, cx);
    let _answer = fixture.login_asks(0, password(true), cx);
    let note = strings::password_not_for_folder("EU");
    assert!(fixture.texts(cx).contains(&note));
    fixture.type_into("login-answer", "s3cret", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    fixture.event(0, SessionEvent::Connected, cx);
    let saved = [id, folder].map(|id| fixture.saved_secret(id, SecretKind::Password, cx).unwrap());
    assert_eq!(saved, ["s3cret", "of the folder"]);
}

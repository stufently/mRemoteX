//! Saved passwords and keys in the properties.

use mrx_core::{AuthKind, SecretSource};
use secrecy::ExposeSecret as _;

use super::*;

const PASSWORD: &str = "correct horse";

#[gpui_kit::test]
async fn properties_never_receive_a_saved_password(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "web-01", cx);
    fixture.select("web-01", cx);
    fixture.click("prop-password-saved", cx);
    fixture.type_into("prop-password", PASSWORD, cx);
    fixture.press("enter", cx);
    let typed = |cx: &mut TestAppContext| fixture.typed_secrets(cx);
    assert_eq!(typed(cx), 0, "a field that nobody sees still has it");
    let saved = fixture.document(cx, |all| {
        let own = all.tree.get(id).unwrap().own.password;
        let Some(SecretSource::Saved(id)) = own else {
            panic!("not saved");
        };
        all.secrets.get(id).unwrap().expose_secret().to_owned()
    });
    assert_eq!(saved, PASSWORD);
    let is_clean = |cx: &mut TestAppContext| {
        let texts = fixture.texts(cx);
        assert!(texts.lines().any(|text| text == strings::SAVED), "{texts}");
        assert!(
            !texts.contains("correct") && !texts.contains("•"),
            "{texts}"
        );
    };
    is_clean(cx);
    fixture.click("prop-password-change", cx);
    is_clean(cx);
    assert_eq!(typed(cx), 0);
    // An empty field changes nothing.
    fixture.press("enter", cx);
    is_clean(cx);
    // Neither does Escape.
    fixture.click("prop-password-change", cx);
    fixture.type_into("prop-password", "other", cx);
    fixture.press("escape", cx);
    assert_eq!(typed(cx), 0);
    fixture.click("tree-search", cx);
    is_clean(cx);

    // It cannot be shown again, so nothing drops it without a question.
    fixture.click("prop-password-remove", cx);
    assert!(fixture.has_dialog(cx));
    fixture.press("enter", cx);
    assert!(fixture.own(id, cx).password.is_some());
    fixture.click("prop-password-ask", cx);
    fixture.choose("remove-agree", cx);
    assert_eq!(fixture.own(id, cx).password, Some(SecretSource::Ask));
    assert_eq!(fixture.document(cx, |all| all.secrets.iter().count()), 0);
}

/// The file of the passwords can be lost. The program asks then.
#[gpui_kit::test]
async fn a_missing_password_is_not_called_saved(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "web-01", cx);
    fixture.save_password(id, PASSWORD, cx);
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, _| {
        workspace.document.secrets = mrx_core::Secrets::default();
    });
    fixture.select("web-01", cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::SAVED_IS_MISSING), "{texts}");
    assert!(!fixture.has("prop-password-copy", cx));
}

#[gpui_kit::test]
async fn a_passphrase_belongs_to_the_own_key(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "web-01", cx);
    fixture.select("web-01", cx);
    assert!(!fixture.has("prop-passphrase-saved", cx));
    fixture.click("prop-auth-key", cx);
    assert_eq!(fixture.own(id, cx).auth, Some(AuthKind::KeyFile));
    fixture.click("prop-key-own", cx);
    // "Copy as path" in the Windows Explorer adds the quotes.
    fixture.replace_text("prop-key", "\"keys/id_ed25519\"", cx);
    fixture.press("enter", cx);
    // A key can log in without a question.
    fixture.choose("login-agree", cx);
    let key = fixture.own(id, cx).key_files;
    assert_eq!(key, Some(vec!["keys/id_ed25519".into()]));
    fixture.click("prop-passphrase-saved", cx);
    fixture.type_into("prop-passphrase", PASSWORD, cx);
    fixture.press("enter", cx);
    assert!(fixture.has("prop-passphrase-change", cx));
    assert!(!fixture.has("prop-passphrase-copy", cx));
    // It opens this key and no other one.
    fixture.replace_text("prop-key", "keys/other", cx);
    fixture.press("enter", cx);
    assert!(fixture.has("remove-agree", cx));
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx), "asked twice");
    assert_eq!(fixture.value_of("prop-key", cx), "keys/id_ed25519");
    assert!(fixture.own(id, cx).passphrase.is_some());
    // Without the key it would stay in the file and never be used.
    fixture.click("prop-key-inherit", cx);
    assert!(
        fixture.own(id, cx).passphrase.is_some(),
        "nobody has agreed"
    );
    fixture.choose("remove-agree", cx);
    let own = fixture.own(id, cx);
    assert!(own.key_files.is_none() && own.passphrase.is_none());
}

/// A server with a key and its saved passphrase, and another key typed for it.
async fn with_another_key(cx: &mut TestAppContext) -> (Fixture, mrx_core::NodeId) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "web-01", cx);
    fixture.set(id, cx, |own| {
        own.auth = Some(AuthKind::KeyFile);
        own.key_files = Some(vec![OLD_KEY.into()]);
    });
    let save = mrx_core::Command::SetSecret {
        id,
        kind: mrx_core::SecretKind::Passphrase,
        value: Some(PASSWORD.into()),
    };
    fixture.run(save, cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-key", "keys/other", cx);
    (fixture, id)
}

const OLD_KEY: &str = "keys/id_ed25519";

#[gpui_kit::test]
async fn a_refused_login_shows_the_old_key_again(cx: &mut TestAppContext) {
    let (fixture, id) = with_another_key(cx).await;
    fixture.press("enter", cx);
    fixture.choose("remove-agree", cx);
    assert!(fixture.has("login-agree", cx));
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.value_of("prop-key", cx), OLD_KEY);
    assert!(fixture.own(id, cx).passphrase.is_some());
}

/// The same question as after Enter.
#[gpui_kit::test]
async fn closing_asks_about_the_passphrase(cx: &mut TestAppContext) {
    let (fixture, id) = with_another_key(cx).await;
    // Twice: somebody is impatient.
    assert!(!fixture.close(cx) && !fixture.close(cx));
    assert!(fixture.has("remove-agree", cx));
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx) && !fixture.is_gone(cx));
    assert!(fixture.own(id, cx).passphrase.is_some());
    assert_eq!(fixture.value_of("prop-key", cx), OLD_KEY);

    fixture.replace_text("prop-key", "keys/other", cx);
    assert!(!fixture.close(cx));
    fixture.choose("remove-agree", cx);
    fixture.choose("login-agree", cx);
    let own = fixture.own(id, cx);
    assert!(own.passphrase.is_none());
    assert_eq!(own.key_files, Some(vec!["keys/other".into()]));
    // Without the passphrase there is nothing that this system cannot save.
    let start = Instant::now();
    while !fixture.is_gone(cx) {
        assert!(start.elapsed() < Duration::from_secs(20), "it stays open");
        std::thread::sleep(Duration::from_millis(5));
    }
}

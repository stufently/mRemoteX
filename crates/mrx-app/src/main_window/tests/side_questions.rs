//! A question about what was typed, while the tree and the properties go.

use mrx_core::{AuthKind, Command, SecretKind};

use super::*;

const KEY: &str = "ctrl-shift-b";

#[gpui_kit::test]
async fn the_question_has_the_keyboard(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "db-01", cx);
    fixture.set(id, cx, |own| {
        own.auth = Some(AuthKind::KeyFile);
        own.key_files = Some(vec!["keys/old".into()]);
    });
    let (kind, value) = (SecretKind::Passphrase, Some("s3cret".into()));
    fixture.run(Command::SetSecret { id, kind, value }, cx);
    fixture.select("db-01", cx);
    let hide = |cx: &mut TestAppContext| {
        fixture.replace_text("prop-key", "keys/new", cx);
        fixture.press(KEY, cx);
        assert!(fixture.has("remove-agree", cx) && !fixture.has("tree-menu", cx));
    };
    let goes_on = |key: &str, cx: &mut TestAppContext| {
        fixture.press(key, cx);
        assert!(!fixture.has_dialog(cx), "{key}");
        assert_eq!(line.take(), "", "{key} was for the question");
        fixture.press("x", cx);
        assert_eq!(line.take(), "x", "{key}: the terminal has the keyboard");
        assert!(fixture.own(id, cx).passphrase.is_some());
        fixture.press(KEY, cx);
        assert_eq!(fixture.value_of("prop-key", cx), "keys/old");
    };
    for key in ["enter", "escape"] {
        hide(cx);
        goes_on(key, cx);
        // The second question, about the login.
        hide(cx);
        fixture.choose("remove-agree", cx);
        assert!(fixture.has("login-agree", cx));
        goes_on(key, cx);
    }
}

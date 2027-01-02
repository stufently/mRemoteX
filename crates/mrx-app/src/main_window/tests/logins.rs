//! A saved password or key that would be used for another login.

use mrx_core::Command;

use super::*;

/// A folder with a port and a server in it with a saved password.
async fn with_password(cx: &mut TestAppContext) -> (Fixture, [mrx_core::NodeId; 2]) {
    let fixture = Fixture::new(cx).await;
    let folder = fixture.folder(None, "EU", cx);
    let server = fixture.server(Some(folder), "web-01", cx);
    fixture.save_password(server, "s3cret", cx);
    let other = fixture.folder(None, "US", cx);
    fixture.set(other, cx, |own| own.user = Some("root".into()));
    fixture.double_click_row("EU", cx);
    (fixture, [folder, server])
}

impl Fixture {
    /// The question names this server, and the document is as before until somebody agrees.
    fn asks_about(&self, name: &str, cx: &mut TestAppContext) {
        assert!(self.has_dialog(cx), "nobody was asked");
        let texts = self.texts(cx);
        let title = strings::LOGIN_CHANGES;
        assert!(texts.contains(title) && texts.contains(name), "{texts}");
    }
}

#[gpui_kit::test]
async fn login_change_asks_first(cx: &mut TestAppContext) {
    let (fixture, [folder, server]) = with_password(cx).await;
    let before = fixture.document(cx, |all| all.clone());
    let unchanged = |cx: &mut TestAppContext| fixture.document(cx, |all| *all == before);

    // The move into another folder.
    let (from, to) = (
        fixture.row_at("web-01", 0.5, cx),
        fixture.row_at("US", 0.5, cx),
    );
    fixture.window(cx, |window, cx| window.drag(from, to, cx));
    fixture.asks_about("web-01", cx);
    assert_eq!(fixture.label_of("login-agree", cx), "OK");
    assert!(unchanged(cx));
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx) && unchanged(cx));

    // The address.
    fixture.select("web-01", cx);
    fixture.replace_text("prop-host", "192.0.2.5", cx);
    fixture.press("enter", cx);
    fixture.asks_about("web-01", cx);
    assert!(unchanged(cx));
    fixture.click("login-agree", cx);
    assert!(fixture.has_dialog(cx) && unchanged(cx), "too fast");
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx) && unchanged(cx));
    assert_eq!(fixture.value_of("prop-host", cx), "web-01.example");

    // The port of the folder.
    fixture.select("EU", cx);
    fixture.click("prop-port-own", cx);
    fixture.replace_text("prop-port", "2222", cx);
    fixture.press("enter", cx);
    fixture.asks_about("web-01", cx);
    assert!(unchanged(cx));
    fixture.choose("login-agree", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.own(folder, cx).port, Some(2222));
    let port = fixture.document(cx, |all| all.tree.resolve(server).unwrap().port.value);
    assert_eq!(port, 2222);
}

/// Another server is concerned by the time somebody agrees.
#[gpui_kit::test]
async fn login_change_asks_again_about_other_servers(cx: &mut TestAppContext) {
    let (fixture, [folder, _]) = with_password(cx).await;
    fixture.select("EU", cx);
    fixture.click("prop-port-own", cx);
    fixture.replace_text("prop-port", "2222", cx);
    fixture.press("enter", cx);
    fixture.asks_about("web-01", cx);
    let new = fixture.server(Some(folder), "db-01", cx);
    fixture.save_password(new, "s3cret", cx);
    let name = "EU renamed".to_owned();
    fixture.run(Command::Rename { id: folder, name }, cx);
    fixture.choose("login-agree", cx);
    fixture.asks_about("db-01", cx);
    assert_eq!(fixture.own(folder, cx).port, None);
    fixture.choose("login-agree", cx);
    assert_eq!(fixture.own(folder, cx).port, Some(2222));
    // The command was made for the document of now.
    assert!(fixture.has_row("EU renamed", cx));
}

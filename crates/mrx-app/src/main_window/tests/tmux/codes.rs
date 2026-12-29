//! A server that wants a one-time code. A code is good for one login, so a tab that comes back
//! has to ask a person again.

use mrx_core::SecretKind;

use super::super::asking::{answer_of, code, is_waiting};
use super::again::SECOND;
use super::*;
use crate::double_click::let_time_pass;

#[gpui_kit::test]
async fn every_login_asks_for_its_own_code(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.save_password(id, "s3cret", cx);
    fixture.open_session(id, billing(port), cx);
    for digits in ["123456", "654321"] {
        assert_eq!(fixture.state(0, cx), "connecting", "{digits}");
        let mut answer = fixture.login_asks(0, code(), cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains("Second step"), "{texts}");
        assert!(!texts.contains("phone"), "of the last login: {texts}");
        assert!(!fixture.has("login-save", cx));
        assert!(is_waiting(&mut answer), "nobody has given {digits}");
        let_time_pass();
        fixture.window(cx, |window, cx| window.input("phone", cx));
        fixture.press("enter", cx);
        fixture.window(cx, |window, cx| window.input(digits, cx));
        fixture.press("enter", cx);
        let expected = ["phone", digits].map(String::from).to_vec();
        assert_eq!(answer_of(&mut answer), Some(expected));

        let wire = fixture.wire(0, cx);
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.find(&Tmux::new(&[(3, "billing")]), cx);
        assert_eq!(wire.programs(), 1);
        fixture.event(0, SessionEvent::Connected, cx);
        assert_eq!(fixture.state(0, cx), "connected");
        fixture.lose(0, cx);
        fixture.wait(SECOND, cx);
    }
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert_eq!(saved.as_deref(), Some("s3cret"), "no code is kept");
}

//! For whom an answer counts, and for how long.

use mrx_core::Command;

use super::super::restoring::saved;
use super::super::tmux::{Tmux, billing};
use super::*;

#[gpui_kit::test]
async fn an_answer_is_saved_for_the_login(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        id,
        port,
        _server,
        ..
    } = stand(cx).await;
    fixture.copies(0, "first", cx);
    fixture.choose(ALLOW, cx);
    assert_eq!(copied(&clipboard), ["first"]);
    let admin = Account {
        host: "127.0.0.1".into(),
        port,
        user: "admin".into(),
    };
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    // The connection is still the old one.
    fixture.copies(0, "second", cx);
    assert_eq!(copied(&clipboard), ["second"]);
    // The next one is not.
    fixture.connected(id, cx);
    fixture.copies(1, "third", cx);
    assert!(fixture.wants_to_copy(cx) && copied(&clipboard).is_empty());
    fixture.choose(NEVER, cx);
    let root = Account {
        user: "root".into(),
        ..admin.clone()
    };
    let expected = [(admin, true), (root, false)];
    assert!(fixture.saved_answers(cx) == expected);
    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);
    assert!(saved(dir.path()).clipboard == expected);
}

#[gpui_kit::test]
async fn a_quick_connection_is_remembered_until_the_end(cx: &mut TestAppContext) {
    let clipboard = free_clipboard(cx);
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    for index in [0, 1] {
        fixture.quick("connect", port, cx);
        fixture.attach(index, cx);
        fixture.event(index, SessionEvent::Connected, cx);
        fixture.copies(index, "text", cx);
        assert_eq!(fixture.wants_to_copy(cx), index == 0);
        if index == 0 {
            let question = format!("127.0.0.1:{port} wants to copy");
            assert!(fixture.texts(cx).contains(&question));
            fixture.choose(ALLOW, cx);
        }
        assert_eq!(copied(&clipboard), ["text"]);
    }
    assert!(fixture.saved_answers(cx).is_empty());
    // The same login in the tree can take it back.
    fixture.here(None, "web-01", port, cx);
    fixture.choose_in_menu("web-01", strings::ASK_AGAIN, cx);
    fixture.copies(1, "text", cx);
    assert!(fixture.wants_to_copy(cx) && copied(&clipboard).is_empty());
}

/// Its tab has the name of the session, which says nothing about the server.
#[gpui_kit::test]
async fn a_session_of_tmux_asks_for_its_server(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        id,
        port,
        _server,
        ..
    } = stand(cx).await;
    let name = "a\u{202e}b".to_owned();
    fixture.run(Command::Rename { id, name }, cx);
    fixture.open_session(id, billing(port), cx);
    let wire = fixture.wire(1, cx);
    fixture.event(1, SessionEvent::LoggedIn, cx);
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    fixture.event(1, SessionEvent::Connected, cx);
    fixture.copies(1, "text", cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("a\u{fffd}b wants to copy"), "{texts}");
    fixture.choose(ALLOW, cx);
    assert_eq!(copied(&clipboard), ["text"]);
    // The shell of the same login needs no other answer.
    fixture.click_tab(0, cx);
    fixture.copies(0, "more", cx);
    assert_eq!(copied(&clipboard), ["more"]);
}

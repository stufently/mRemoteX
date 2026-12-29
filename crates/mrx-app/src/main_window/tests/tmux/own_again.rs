//! The connection only for the list of the sessions, after the tab has come back.

use super::super::line::has_connection;
use super::again::SECOND;
use super::own::{NO_ROOM, forget_connection, with_password};
use super::*;

/// The tab connects by itself or with Enter, up to a tree that finds no room.
fn come_back(fixture: &Fixture, server: &TcpListener, cx: &mut TestAppContext) {
    let tmux = Tmux::new(&[(3, "billing")]);
    assert_eq!(fixture.state(0, cx), "connecting");
    let wire = fixture.wire(0, cx);
    forget_connection(server);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&tmux, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    wire.answer(NO_ROOM, cx);
}

/// A login that has failed would fail again, all night. One that was only lost would not.
#[gpui_kit::test]
async fn only_a_lost_one_comes_back_with_the_tab(cx: &mut TestAppContext) {
    let cancelled = || SessionEvent::Failed(SshError::LoginCancelled);
    let lost = || SessionEvent::Failed(SshError::ConnectionLost);
    type Say = fn() -> SessionEvent;
    let cases: [(&str, Say, bool); 3] = [
        ("cancelled", cancelled, false),
        ("lost during the login", lost, true),
        ("logged in", || SessionEvent::LoggedIn, true),
    ];
    for (what, event, comes_back) in cases {
        let (fixture, id, server, shell) = with_password(Some("s3cret"), cx).await;
        drop(shell);
        let port = server.local_addr().unwrap().port();
        fixture.close_tab(0, cx);
        fixture.open_session(id, billing(port), cx);
        come_back(&fixture, &server, cx);
        assert!(has_connection(&server), "{what}: the first one");
        fixture.own_wire(id, cx);
        fixture.own_event(id, event(), cx);

        fixture.lose(0, cx);
        fixture.wait(SECOND, cx);
        come_back(&fixture, &server, cx);
        assert_eq!(has_connection(&server), comes_back, "{what}");
        if !comes_back {
            fixture.lose(0, cx);
            fixture.press_enter_later(cx);
            come_back(&fixture, &server, cx);
            assert!(has_connection(&server), "{what}: a person is there");
        }
    }
}

/// It can still wait for its turn when the login before it fails.
#[gpui_kit::test]
async fn a_stopped_one_does_not_come_back_with_the_tab(cx: &mut TestAppContext) {
    let (fixture, id, server, _shell) = with_password(Some("s3cret"), cx).await;
    let port = server.local_addr().unwrap().port();
    fixture.close_tab(0, cx);
    fixture.open_session(id, billing(port), cx);
    fixture.open_server(id, cx);
    forget_connection(&server);
    come_back(&fixture, &server, cx);
    assert!(!has_connection(&server), "the other tab logs in");
    let cancelled = SessionEvent::Failed(SshError::LoginCancelled);
    fixture.event(1, cancelled, cx);
    fixture.close_tab(1, cx);
    assert!(!has_connection(&server));

    fixture.lose(0, cx);
    fixture.wait(SECOND, cx);
    come_back(&fixture, &server, cx);
    assert!(!has_connection(&server));
}

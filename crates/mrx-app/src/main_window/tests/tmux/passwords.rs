//! A saved password that is wrong goes out once, however many tabs and connections have it.

use mrx_ssh::LoginPrompt as _;

use super::super::leaks::{open_folder, server::Server, window::wait_for};
use super::super::line::has_connection;
use super::again::{LONG, SECOND, invoices};
use super::own::{NO_ROOM, forget_connection, with_password};
use super::*;
use crate::double_click::let_time_pass;
use crate::main_window::tmux::session_origin;

const REFUSED: &str = "Not connected: the server has refused the saved password.";

/// The user types the right one and does not save it.
#[gpui_kit::test]
async fn six_tabs_send_a_wrong_password_once(cx: &mut TestAppContext) {
    let server = Server::taking("right");
    // With passwords in it.
    let fixture = open_folder(tempfile::tempdir().unwrap(), cx).await;
    let id = fixture.here(None, "web-01", server.port, cx);
    fixture.save_password(id, "0ld", cx);
    fixture.update(cx, |main, window, cx| {
        let other = |id| SavedSession {
            id,
            ..billing(server.port)
        };
        let sessions = [billing(server.port), invoices(server.port)];
        for session in sessions.into_iter().chain((10..14).map(other)) {
            main.add_tab(session_origin(id, session), window, cx);
        }
        main.tabs.activate(0);
        main.remember_tabs(cx);
    });
    fixture.wait_until_saved(cx);
    let fixture = open_folder(fixture.quit(cx), cx).await;
    wait_for("no key", &fixture, cx, |cx| fixture.has("key-trust", cx));
    fixture.choose("key-trust", cx);
    let asks = |cx: &mut TestAppContext| fixture.has("login-answer", cx);
    let is_connected = |index, cx: &mut TestAppContext| fixture.state(index, cx) == "connected";
    wait_for("no question", &fixture, cx, asks);
    assert!(fixture.texts(cx).contains(strings::WRONG_LAST_PASSWORD));
    assert_eq!(server.passwords(), ["0ld"]);
    let_time_pass();
    fixture.type_into("login-answer", "right", cx);
    fixture.choose("login-submit", cx);
    wait_for("no login", &fixture, cx, |cx| is_connected(0, cx));
    fixture.wait(LONG, cx);
    assert_eq!(fixture.reasons(cx), [REFUSED; 5]);
    assert_eq!(server.passwords(), ["right"]);

    // Enter asks at once.
    fixture.update(cx, |main, window, cx| main.select_tab(1, window, cx));
    fixture.press_enter_later(cx);
    wait_for("no question", &fixture, cx, asks);
    assert_eq!(server.passwords(), [""; 0]);
    assert!(!fixture.texts(cx).contains(strings::WRONG_LAST_PASSWORD));
    let_time_pass();
    fixture.type_into("login-answer", "right", cx);
    fixture.choose("login-submit", cx);
    wait_for("no login", &fixture, cx, |cx| is_connected(1, cx));
    assert_eq!(server.passwords(), ["right"]);

    // Nobody has kept what was typed, so without a person there is no way in.
    fixture.lose(0, cx);
    fixture.wait(LONG, cx);
    assert_eq!(fixture.state(0, cx), "ended");
    assert_eq!(fixture.reasons(cx), [REFUSED; 5]);
    assert_eq!(server.passwords(), [""; 0]);
}

/// Two servers of the tree are the same one, and the first is on its way in.
#[gpui_kit::test]
async fn a_silent_login_waits_for_the_other(cx: &mut TestAppContext) {
    for is_refused in [false, true] {
        let (fixture, first, server, tab) = with_password(Some("s3cret"), cx).await;
        let port = server.local_addr().unwrap().port();
        let second = fixture.here(None, "web-02", port, cx);
        fixture.save_password(second, "s3cret", cx);
        drop(tab);
        fixture.close_tab(0, cx);
        let tab = fixture.shell(first, cx);
        fixture.open_server(second, cx);
        fixture.wire(1, cx);
        forget_connection(&server);
        forget_connection(&server);

        tab.answer(NO_ROOM, cx);
        assert!(!has_connection(&server), "two logins at once");
        if is_refused {
            fixture.tab_verdict(1, cx).refused();
            // The user types the right one, and does not save it.
        }
        fixture.event(1, SessionEvent::Connected, cx);
        fixture.wait(SECOND, cx);
        assert_eq!(has_connection(&server), !is_refused);
    }
}

/// The connection only for the sessions counts for the tabs too.
#[gpui_kit::test]
async fn a_lost_tab_waits_for_a_silent_login(cx: &mut TestAppContext) {
    for what in ["logged in", "refused", "failed"] {
        let (fixture, id, server, tab) = with_password(Some("s3cret"), cx).await;
        let port = server.local_addr().unwrap().port();
        fixture.open_session(id, billing(port), cx);
        fixture.lose(1, cx);
        forget_connection(&server);
        tab.answer(NO_ROOM, cx);
        assert!(has_connection(&server), "only for the sessions");
        let verdict = fixture.own_verdict(id, cx);
        fixture.own_wire(id, cx);
        fixture.wait(LONG, cx);
        assert_eq!(fixture.state(1, cx), "ended");
        assert!(!has_connection(&server));
        match what {
            "refused" => {
                verdict.refused();
                fixture.own_event(id, SessionEvent::Failed(SshError::LoginCancelled), cx);
                assert_eq!(fixture.reasons(cx), [REFUSED]);
            }
            "failed" => {
                fixture.own_event(id, SessionEvent::Failed(SshError::AuthFailed), cx);
                assert_eq!(fixture.reasons(cx), [strings::ANOTHER_LOGIN_FAILED]);
            }
            _ => {
                fixture.own_event(id, SessionEvent::LoggedIn, cx);
                assert_eq!(fixture.state(1, cx), "connecting");
            }
        }
        fixture.wait(LONG, cx);
        assert_eq!(has_connection(&server), what == "logged in", "{what}");
    }
}

/// It has the password already, and has not sent it yet.
#[gpui_kit::test]
async fn a_login_on_its_way_hears_of_the_refusal(cx: &mut TestAppContext) {
    let (fixture, id, _server, _tab) = with_password(Some("s3cret"), cx).await;
    fixture.open_server(id, cx);
    fixture.open_server(id, cx);
    let may_send = |index, cx: &TestAppContext| {
        fixture.main.read_with(cx, |main, _| {
            let login = main.tabs.iter().nth(index).unwrap().login.as_ref().unwrap();
            login.prompt.may_send_saved()
        })
    };
    assert!(may_send(2, cx));
    // The window has not heard of it yet.
    fixture.tab_verdict(1, cx).refused();
    assert!(!may_send(2, cx));
    // A person may try it once more, until it is refused again.
    fixture.open_server(id, cx);
    assert!(may_send(3, cx));
    fixture.tab_verdict(2, cx).refused();
    assert!(!may_send(3, cx));
}

/// The server of the first tab has another user now, so its login never begins.
#[gpui_kit::test]
async fn a_login_that_cannot_begin_holds_nobody(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let servers = ["web-01", "web-02"].map(|name| {
        let id = fixture.here(None, name, port, cx);
        fixture.open_session(id, billing(port), cx);
        id
    });
    fixture.set(servers[0], cx, |own| own.user = Some("root".into()));
    fixture.lose(0, cx);
    fixture.wait(SECOND / 10, cx);
    fixture.lose(1, cx);
    fixture.wait(LONG, cx);
    assert_eq!(fixture.states(cx), ["ended", "connecting"]);
    assert_eq!(fixture.reasons(cx), [strings::ACCOUNT_CHANGED]);
}

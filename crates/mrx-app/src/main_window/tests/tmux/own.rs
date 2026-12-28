//! The connection only for the list of the sessions, for servers with room for one command.

use mrx_core::AuthKind;
use mrx_ssh::{LoginPrompt as _, Refused};

use super::super::line::has_connection;
use super::listed::PAUSE;
use super::*;
use crate::tmux::OwnEvent;

const NO_ROOM: Answer = Err(ExecError::NoChannel);

/// The one of a tab, if it has come at all before the test took its place.
fn forget_connection(server: &TcpListener) {
    has_connection(server);
}

/// A server with this saved password and one tab.
async fn with_password(
    password: Option<&str>,
    cx: &mut TestAppContext,
) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    if let Some(password) = password {
        fixture.save_password(id, password, cx);
    }
    let wire = fixture.shell(id, cx);
    forget_connection(&server);
    (fixture, id, server, wire)
}

#[gpui_kit::test]
async fn a_busy_server_gets_one_more_connection(cx: &mut TestAppContext) {
    let (fixture, id, server, tab) = with_password(Some("s3cret"), cx).await;
    tab.answer(NO_ROOM, cx);
    assert!(has_connection(&server));
    let own = fixture.own_wire(id, cx);
    assert_eq!(own.polls(), 0, "not before the login");
    fixture.own_event(id, OwnEvent::Session(SessionEvent::LoggedIn), cx);
    own.find(&Tmux::new(&[(3, "billing")]), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing"]);
    // Another tab without room does not bring another connection.
    let second = fixture.shell(id, cx);
    forget_connection(&server);
    for _ in 0..3 {
        fixture.wait(PAUSE, cx);
        for wire in [&tab, &second, &own] {
            if wire.polls() > 0 {
                let is_own = Rc::ptr_eq(&wire.polls, &own.polls);
                match is_own {
                    true => wire.find(&Tmux::new(&[(3, "billing")]), cx),
                    false => wire.answer(NO_ROOM, cx),
                }
            }
        }
    }
    assert!(!has_connection(&server));
    assert_eq!(fixture.rows(cx), ["web-01", "billing"]);
    fixture.close_tab(0, cx);
    assert!(!own.closed.get());
    fixture.close_tab(0, cx);
    assert!(own.closed.get(), "it is only for the tabs");
    assert_eq!(fixture.rows(cx), ["web-01", "billing, disconnected"]);
}

/// A server can take the login and still run no command, and a person can connect meanwhile.
#[gpui_kit::test]
async fn one_more_connection_is_enough(cx: &mut TestAppContext) {
    let (fixture, id, server, first) = with_password(Some("s3cret"), cx).await;
    first.answer(NO_ROOM, cx);
    assert!(has_connection(&server));
    let own = fixture.own_wire(id, cx);
    let second = fixture.shell(id, cx);
    forget_connection(&server);
    second.answer(NO_ROOM, cx);
    fixture.own_event(id, OwnEvent::Session(SessionEvent::LoggedIn), cx);
    own.answer(NO_ROOM, cx);
    assert!(!has_connection(&server));
    assert!(!own.closed.get());
    assert_eq!(fixture.rows(cx), ["web-01, no data"]);
    fixture.wait(PAUSE * 10, cx);
    let polls = [&first, &second, &own].map(|wire| wire.polls());
    assert_eq!(polls.iter().sum::<usize>(), 1, "they are still asked");
}

/// It fails without a word to anybody, and is not tried again without a person.
#[gpui_kit::test]
async fn a_failed_login_is_not_repeated(cx: &mut TestAppContext) {
    let (fixture, id, server, tab) = with_password(Some("s3cret"), cx).await;
    tab.answer(NO_ROOM, cx);
    assert!(has_connection(&server));
    let own = fixture.own_wire(id, cx);
    fixture.own_event(id, OwnEvent::Refused, cx);
    let failed = OwnEvent::Session(SessionEvent::Failed(SshError::LoginCancelled));
    fixture.own_event(id, failed, cx);
    assert!(own.closed.get());
    assert_eq!(fixture.rows(cx), ["web-01, no data"]);
    assert!(!fixture.has_dialog(cx) && fixture.problem(cx).is_none());
    // The tab is asked from time to time: it can have room by now.
    fixture.wait(PAUSE * 10, cx);
    tab.answer(NO_ROOM, cx);
    assert!(!has_connection(&server));

    // Also a person who connects does not make a refused password go out in silence.
    let second = fixture.shell(id, cx);
    forget_connection(&server);
    second.answer(NO_ROOM, cx);
    fixture.wait(PAUSE, cx);
    assert!(!has_connection(&server));
    // Another one deserves a try, with the next tab.
    fixture.save_password(id, "0ther", cx);
    let third = fixture.shell(id, cx);
    forget_connection(&server);
    third.answer(NO_ROOM, cx);
    assert!(has_connection(&server));
}

#[gpui_kit::test]
async fn without_a_good_secret_nothing_connects(cx: &mut TestAppContext) {
    for what in ["no password", "refused in the tab", "no key file"] {
        let password = (what == "refused in the tab").then_some("s3cret");
        let (fixture, id, server, tab) = with_password(password, cx).await;
        match what {
            "refused in the tab" => {
                // The login of the next tab hears it before the question.
                fixture.open_server(id, cx);
                let refused = fixture.wire(1, cx);
                forget_connection(&server);
                fixture.update(cx, |main, _, _| {
                    let tab = main.tabs.iter().nth(1).unwrap();
                    tab.login
                        .as_ref()
                        .unwrap()
                        .prompt
                        .refused(Refused::Password);
                });
                fixture.event(1, SessionEvent::Failed(SshError::AuthFailed), cx);
                assert!(refused.closed.get());
            }
            "no key file" => fixture.set(id, cx, |own| own.auth = Some(AuthKind::KeyFile)),
            _ => {}
        }
        tab.answer(NO_ROOM, cx);
        assert!(!has_connection(&server), "{what}");
        assert_eq!(fixture.rows(cx), ["web-01, no data"], "{what}");
    }
}

/// The password that the user types after a refusal is not the saved one.
#[gpui_kit::test]
async fn a_wrong_typed_password_says_nothing_about_the_saved_one(cx: &mut TestAppContext) {
    let (fixture, id, server, tab) = with_password(None, cx).await;
    fixture.open_server(id, cx);
    fixture.wire(1, cx);
    forget_connection(&server);
    fixture.update(cx, |main, _, _| {
        let prompt = main.tabs.iter().nth(1).unwrap().login.as_ref().unwrap();
        drop(prompt.prompt.ask(super::super::asking::password(false)));
        prompt.prompt.refused(Refused::Password);
    });
    fixture.event(1, SessionEvent::Failed(SshError::AuthFailed), cx);
    let refused = fixture.main.read_with(cx, |main, cx| {
        let document = &main.stage.workspace().unwrap().read(cx).document;
        let account = crate::login_target::Target::of(document, id)
            .unwrap()
            .account();
        !main.logins.refusals.queue.may_send_saved(&account)
    });
    assert!(!refused);
    drop(tab);
}

/// The window can close, or the last tab, while the connection logs in.
#[gpui_kit::test]
async fn a_login_ends_with_the_last_tab(cx: &mut TestAppContext) {
    let (fixture, id, server, tab) = with_password(Some("s3cret"), cx).await;
    tab.answer(NO_ROOM, cx);
    assert!(has_connection(&server));
    let own = fixture.own_wire(id, cx);
    fixture.close_tab(0, cx);
    assert!(own.closed.get());
    let sessions = fixture.sessions(cx);
    let number = sessions.read_with(cx, |sessions, _| sessions.own_number(id));
    assert_eq!(number, None);
}

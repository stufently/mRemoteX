//! From the click to the running client.

use mrx_core::SecretKind;

use super::super::asking::{answer_of, password};
use super::super::line::has_connection;
use super::*;

#[gpui_kit::test]
async fn the_client_starts_after_the_answer(cx: &mut TestAppContext) {
    let (fixture, id, server, _) = opened(cx).await;
    fixture.set(id, cx, |own| own.login_command = Some("ls".into()));
    // Connects again, with the command of the server.
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    assert!(has_connection(&server));
    let wire = fixture.wire(0, cx);
    let type_early = |cx: &mut TestAppContext| fixture.press("x", cx);
    type_early(cx);
    assert_eq!((wire.polls(), wire.programs()), (0, 0));

    fixture.event(0, SessionEvent::LoggedIn, cx);
    type_early(cx);
    // With MaxSessions 1 there is no room for both.
    assert_eq!((wire.polls(), wire.programs()), (1, 0));
    assert_eq!(fixture.state(0, cx), "connecting");
    wire.find(&Tmux::new(&[(0, "other"), (3, "billing")]), cx);
    type_early(cx);
    assert_eq!((wire.polls(), wire.programs()), (0, 1));
    let program = wire.programs.borrow()[0].clone();
    for part in ["attach-session -t $3'", "812", "1798300000", "1798300100"] {
        assert!(program.contains(part), "{part}: {program}");
    }
    assert!(!program.contains("billing"), "{program}");
    assert_eq!(fixture.state(0, cx), "connecting");

    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.state(0, cx), "connected");
    fixture.press("y", cx);
    assert_eq!(
        wire.sent(),
        "y",
        "neither the command nor what was typed early"
    );
    // Nor does the load test type into it: an agent can be there.
    fixture.update(cx, |main, _, _| main.fill_scrollback());
    assert_eq!(wire.sent(), "");
}

#[gpui_kit::test]
async fn a_session_has_one_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let [first, second] = ["web-01", "web-02"].map(|name| fixture.here(None, name, port, cx));
    let mut renamed = billing(port);
    renamed.name = "invoices".into();
    fixture.open_session(first, billing(port), cx);
    // The same numbers and the same name on another server.
    fixture.open_session(second, billing(port), cx);
    assert_eq!(fixture.titles(cx), ["billing", "billing"]);
    assert_eq!(fixture.active(cx), Some(1));
    fixture.open_session(first, renamed, cx);
    assert_eq!(fixture.tabs(cx), 2);
    assert_eq!(fixture.active(cx), Some(0));

    // Its tab connects again if it is over.
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.open_session(first, billing(port), cx);
    assert_eq!(fixture.tabs(cx), 2);
    assert_eq!(fixture.state(0, cx), "connecting");

    // Only the number is the same: tmux was started anew.
    let mut other = billing(port);
    other.start += 1;
    fixture.open_session(first, other, cx);
    assert_eq!(fixture.tabs(cx), 3);
}

#[gpui_kit::test]
async fn the_tab_has_the_name_of_now(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&Tmux::new(&[(3, "in\u{202e}voices")]), cx);
    assert_eq!(fixture.titles(cx), ["in\u{fffd}voices"]);
    let saved = fixture.document(cx, |all| all.session.tabs.clone());
    let [mrx_core::SavedTab::Tmux { session, .. }] = &saved[..] else {
        panic!("another tab");
    };
    assert!(session.name == "in\u{202e}voices");
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&Tmux::new(&[]), cx);
    let reason = "The session \"in\u{fffd}voices\" has ended.";
    assert_eq!(fixture.reasons(cx), [reason]);
}

/// There is no shell that would tell the end of the login.
#[gpui_kit::test]
async fn a_typed_password_is_saved_after_the_login(cx: &mut TestAppContext) {
    let (fixture, id, _server, _wire) = opened(cx).await;
    // As after a saved password that the server has refused.
    let mut answer = fixture.login_asks(0, password(true), cx);
    assert!(fixture.texts(cx).contains(strings::WRONG_LAST_PASSWORD));
    fixture.type_into("login-answer", "s3cret", cx);
    fixture.click("login-save", cx);
    fixture.choose("login-submit", cx);
    assert_eq!(answer_of(&mut answer), Some(vec!["s3cret".into()]));
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert_eq!(saved.as_deref(), Some("s3cret"));
}

/// The session was created, but not all of it was done.
#[gpui_kit::test]
async fn an_incomplete_session_is_shown_with_a_word(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = opened(cx).await;
    fixture.update(cx, |main, _, _| {
        let tab = main.tabs.iter_mut().next().unwrap();
        tab.tmux.as_mut().unwrap().incomplete = true;
    });
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.state(0, cx), "connected");
    let text = "The session was created, but the command was not typed.";
    assert!(fixture.texts(cx).contains(text));
}

/// Only the login has checked the key. What another tab has seen after that stays.
#[gpui_kit::test]
async fn only_a_login_vouches_for_the_key(cx: &mut TestAppContext) {
    let (fixture, id, server, wire) = opened(cx).await;
    let port = server.local_addr().unwrap().port();
    let tmux = Tmux::new(&[(3, "billing")]);
    fixture.open_server(id, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    let changed = SshError::HostKeyChanged {
        old: "SHA256:old".into(),
        new: "SHA256:new".into(),
    };
    fixture.event(1, SessionEvent::Failed(changed), cx);
    fixture.click("key-refuse", cx);
    fixture.update(cx, |main, window, cx| {
        let id = main.tabs.iter().nth(1).unwrap().id;
        main.ask_to_replace(id, window, cx);
    });
    let is_offered = |cx: &TestAppContext| {
        fixture.main.read_with(cx, |main, _| {
            let offered = main.tabs.iter().nth(1).unwrap().changed_key.is_some();
            assert_eq!(main.notices.first().is_some(), offered);
            offered
        })
    };
    assert!(is_offered(cx));
    wire.find(&tmux, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert!(is_offered(cx), "the client has started");
    let exit_status = Some(0);
    fixture.event(0, SessionEvent::Exited { exit_status }, cx);
    assert!(is_offered(cx), "the client has ended");
    wire.find(&tmux, cx);

    fixture.open_session(id, billing(port), cx);
    fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert!(!is_offered(cx), "a new login with the trusted key");
}

/// Each try has its number.
#[gpui_kit::test]
async fn a_former_connection_changes_nothing(cx: &mut TestAppContext) {
    let (fixture, _, _server, old) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    let former = fixture.main.read_with(cx, |main, _| {
        let tab = main.tabs.active_tab().unwrap();
        (tab.id, tab.attempt)
    });
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    let new = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    old.find(&Tmux::new(&[]), cx);
    let (id, attempt) = former;
    fixture.update(cx, |main, window, cx| {
        for event in [
            SessionEvent::Failed(SshError::AuthFailed),
            SessionEvent::Connected,
        ] {
            main.on_event_of(id, attempt, Some(event), window, cx);
        }
        main.on_event_of(id, attempt, None, window, cx);
    });
    assert_eq!(fixture.state(0, cx), "connecting");
    assert_eq!((new.polls(), new.programs(), old.programs()), (1, 0, 0));
    new.find(&Tmux::new(&[(3, "billing")]), cx);
    assert_eq!((new.programs(), old.programs()), (1, 0));
}

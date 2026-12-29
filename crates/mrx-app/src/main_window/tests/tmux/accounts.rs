//! A session belongs to the login that has found it: the same numbers on another server or of
//! another user are another session, and a password must not go there.

use mrx_core::Command;

use super::super::line::has_connection;
use super::listed::{PAUSE, listed};
use super::*;

const CHANGED: &str = "The address or the user of this server has changed.";

#[gpui_kit::test]
async fn another_login_is_not_even_tried(cx: &mut TestAppContext) {
    type Change = fn(&Fixture, [NodeId; 2], &mut TestAppContext);
    let changes: [(&str, Change); 5] = [
        ("address", |fixture, [_, id], cx| {
            let host = "127.0.0.2".to_owned();
            fixture.run(Command::SetHost { id, host }, cx);
        }),
        ("port", |fixture, [_, id], cx| {
            fixture.set(id, cx, |own| own.port = Some(1));
        }),
        ("user", |fixture, [_, id], cx| {
            fixture.set(id, cx, |own| own.user = Some("root".into()));
        }),
        ("user of the folder", |fixture, [folder, _], cx| {
            fixture.set(folder, cx, |own| own.user = Some("root".into()));
        }),
        ("no user", |fixture, [folder, _], cx| {
            fixture.set(folder, cx, |own| own.user = None);
        }),
    ];
    for (what, change) in changes {
        let fixture = Fixture::new(cx).await;
        let (server, port) = silent_server();
        let folder = fixture.folder(None, "EU", cx);
        fixture.set(folder, cx, |own| own.user = Some("admin".into()));
        let id = fixture.here(Some(folder), "web-01", port, cx);
        fixture.set(id, cx, |own| own.user = None);
        fixture.save_password(id, "s3cret", cx);
        fixture.open_session(id, billing(port), cx);
        assert!(has_connection(&server), "{what}");
        fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);

        change(&fixture, [folder, id], cx);
        let attempt = |cx: &TestAppContext| {
            fixture
                .main
                .read_with(cx, |main, _| main.tabs.active_tab().unwrap().attempt)
        };
        let before = attempt(cx);
        fixture.press_enter_later(cx);
        assert_eq!(fixture.reasons(cx), [CHANGED], "{what}");
        assert_eq!(attempt(cx), before, "{what}: nothing was begun");
        assert!(!has_connection(&server), "{what}");
        assert!(fixture.last_line(0, cx).starts_with(CHANGED), "{what}");
        // The same from the tree, with a session that was found before.
        let mut other = billing(port);
        other.id = 4;
        fixture.open_session(id, other, cx);
        assert_eq!(fixture.reasons(cx), [CHANGED, CHANGED], "{what}");
        assert!(!has_connection(&server), "{what}");
    }
}

#[gpui_kit::test]
async fn another_spelling_is_the_same_address(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let host = "LOCALHOST".to_owned();
    fixture.run(Command::SetHost { id, host }, cx);
    let mut session = billing(port);
    session.host = "localhost".into();
    fixture.open_session(id, session.clone(), cx);
    assert_eq!(fixture.state(0, cx), "connecting");
    // With another user the same numbers are another session.
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    session.user = "root".into();
    fixture.open_session(id, session, cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(1)));
}

/// What is typed in the properties counts first.
#[gpui_kit::test]
async fn a_typed_address_counts(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-port", "2222", cx);
    fixture.open_session(id, billing(port), cx);
    assert_eq!(fixture.own(id, cx).port, Some(2222));
    assert_eq!(fixture.reasons(cx), [CHANGED]);
    assert!(!has_connection(&server));
    // A bad one stops the first connection of a new session.
    fixture.make_tall(cx);
    fixture.replace_text("prop-port", "70000", cx);
    fixture.new_session("billing", "", cx);
    fixture.choose("session-create", cx);
    assert_eq!(fixture.tabs(cx), 1);
}

#[gpui_kit::test]
async fn a_deleted_server_is_told(cx: &mut TestAppContext) {
    let (fixture, id, server, _wire) = opened(cx).await;
    has_connection(&server);
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.run(Command::Remove { id }, cx);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.reasons(cx), [strings::SERVER_IS_GONE]);
    assert!(!has_connection(&server));
}

/// The keys of tmux can bring one session into two tabs.
#[gpui_kit::test]
async fn the_tab_that_shows_the_session_is_the_one(cx: &mut TestAppContext) {
    let two = [(3, "billing"), (7, "invoices")];
    let (fixture, id, server, wire) = listed(&Tmux::new(&two), cx).await;
    fixture.client("billing", 4711, &Tmux::new(&two), cx);
    fixture.client("invoices", 4712, &Tmux::new(&two), cx);
    fixture.wait(PAUSE, cx);
    let both = Tmux {
        clients: vec![(4711, 7), (4712, 7)],
        ..Tmux::new(&two)
    };
    wire.find(&both, cx);
    assert_eq!(fixture.titles(cx), ["web-01", "invoices", "invoices"]);
    let invoices = SavedSession {
        id: 7,
        name: "invoices".into(),
        ..billing(server.local_addr().unwrap().port())
    };
    let lose = |index, cx: &mut TestAppContext| {
        fixture.event(index, SessionEvent::Failed(SshError::ConnectionLost), cx);
    };
    let open = |cx: &mut TestAppContext| {
        fixture.update(cx, |main, _, _| main.tabs.activate(0));
        fixture.open_session(id, invoices.clone(), cx);
        let states = [1, 2].map(|index| fixture.state(index, cx));
        (fixture.active(cx), states)
    };
    lose(1, cx);
    assert_eq!(open(cx), (Some(2), ["ended", "connected"]));
    lose(2, cx);
    fixture.press_enter_later(cx);
    assert_eq!(open(cx), (Some(2), ["ended", "connecting"]));
    lose(2, cx);
    assert_eq!(open(cx), (Some(1), ["connecting", "ended"]));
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
            assert_eq!(main.notices.next(None).is_some(), offered);
            offered
        })
    };
    assert!(is_offered(cx));
    wire.find(&tmux, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert!(is_offered(cx), "the client has started");
    wire.find(&tmux, cx);
    let exit_status = Some(0);
    fixture.event(0, SessionEvent::Exited { exit_status }, cx);
    assert!(is_offered(cx), "the client has ended");
    wire.find(&tmux, cx);

    fixture.open_session(id, billing(port), cx);
    fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert!(!is_offered(cx), "a new login with the trusted key");
}

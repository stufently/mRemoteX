//! Another try after nothing was created: over the same connection, or over a new one.

use super::super::line::has_connection;
use super::creating::{created, creating};
use super::ending::said;
use super::*;

#[gpui_kit::test]
async fn another_try_goes_over_the_same_connection(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = creating(cx).await;
    assert!(has_connection(&server));
    wire.say(&said("~R1\n", "duplicate session: billing\n"), cx);
    crate::double_click::let_time_pass();
    fixture.replace_text("session-name", "billing-2", cx);
    fixture.choose("session-create", cx);
    assert!(!fixture.has_dialog(cx));
    assert!(wire.creations()[0].contains(" -s 'billing-2' "));
    assert_eq!((fixture.tabs(cx), wire.polls()), (1, 1));
    assert!(!has_connection(&server));
    wire.say(&created(0), cx);
    wire.find(&Tmux::new(&[(3, "billing-2")]), cx);
    assert_eq!(wire.programs(), 1);
}

/// They count for the next connection, and this one is there already.
#[gpui_kit::test]
async fn bad_properties_do_not_stop_another_try(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = creating(cx).await;
    fixture.make_tall(cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-port", "70000", cx);
    wire.say(&said("~NOFOLDER\n", ""), cx);
    fixture.leave_fields(cx);
    fixture.choose("session-create", cx);
    assert_eq!(wire.creations().len(), 1);
}

/// The connection is still one to the former account.
#[gpui_kit::test]
async fn a_changed_account_gets_no_other_try(cx: &mut TestAppContext) {
    for what in ["user", "port"] {
        let (fixture, id, server, wire) = creating(cx).await;
        let (other, port) = silent_server();
        has_connection(&server);
        wire.say(&said("~NOFOLDER\n", ""), cx);
        fixture.set(id, cx, |own| match what {
            "user" => own.user = Some("root".into()),
            _ => own.port = Some(port),
        });
        fixture.choose("session-create", cx);
        assert_eq!(wire.polls(), 0, "{what}");
        assert_eq!(fixture.reasons(cx), [strings::ACCOUNT_CHANGED], "{what}");
        assert!(wire.closed.get(), "{what}");
        fixture.wait(Duration::from_secs(60), cx);
        assert!(!has_connection(&server) && !has_connection(&other));

        // A person goes on, with the new account and with what was typed.
        fixture.press_enter_later(cx);
        let now = if what == "user" { &server } else { &other };
        assert!(has_connection(now), "{what}");
        let wire = fixture.wire(0, cx);
        fixture.event(0, SessionEvent::LoggedIn, cx);
        let script = wire.creations().remove(0);
        assert!(script.contains(" -s 'billing' "), "{what}: {script}");
    }
}

/// The connection can go while the window is open. Then another one creates the session.
#[gpui_kit::test]
async fn a_lost_connection_does_not_close_the_window(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = creating(cx).await;
    has_connection(&server);
    wire.say(&said("~NOFOLDER\n", ""), cx);
    fixture.lose(0, cx);
    assert!(fixture.has("session-name", cx));
    crate::double_click::let_time_pass();
    fixture.replace_text("session-folder", "/srv", cx);
    fixture.choose("session-create", cx);
    assert!(has_connection(&server));
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert!(wire.creations()[0].contains("\nd='/srv'\n"));
    assert_eq!(fixture.tabs(cx), 1);
}

/// The login has failed or the server runs no command, so the session cannot be there.
#[gpui_kit::test]
async fn what_was_never_sent_can_be_sent(cx: &mut TestAppContext) {
    // Before the login: the tab waits for a person, and then goes on with the same session.
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    fixture.new_session("billing", "~/billing", cx);
    fixture.choose("session-create", cx);
    has_connection(&server);
    fixture.lose(0, cx);
    assert_eq!(fixture.state(0, cx), "ended");
    let says = fixture.says(0, cx);
    assert!(!says.contains("not known") && !says.contains("Trying again"));
    fixture.wait(Duration::from_secs(60), cx);
    assert!(!has_connection(&server), "a person decides");
    fixture.press_enter_later(cx);
    assert!(has_connection(&server) && !fixture.has_dialog(cx));
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert!(wire.creations()[0].contains(" -s 'billing' "));

    // Without a channel. The window has everything, and another connection is needed.
    wire.answer(Err(ExecError::NoChannel), cx);
    let reason = "Nothing was created: the server runs no command.";
    assert_eq!(fixture.reasons(cx), [reason]);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.value_of("session-name", cx), "billing");
    fixture.choose("session-create", cx);
    assert!(has_connection(&server));
}

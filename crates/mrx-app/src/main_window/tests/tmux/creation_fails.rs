//! Nothing was created: the window comes back with what was typed and says why.

use super::super::line::has_connection;
use super::creating::{created, creating};
use super::ending::said;
use super::*;

type Say = Box<dyn Fn(&str) -> Answer>;

#[gpui_kit::test]
async fn the_window_comes_back_with_the_reason(cx: &mut TestAppContext) {
    let cases: [(Say, &str); 6] = [
        (
            Box::new(said("~R1\n", "duplicate session: billing\n")),
            "There is already a session with this name.",
        ),
        (
            Box::new(said("~NOFOLDER\n", "")),
            "There is no such folder on the server, or this user may not open it.",
        ),
        (
            Box::new(said("~NOTMUX\n", "")),
            "tmux is not installed on this server.",
        ),
        (
            Box::new(said("~R1\n", "server exited unexpectedly\n")),
            "tmux on the server was just ending, so nothing was created.",
        ),
        (
            Box::new(said("~R1\n", "bad \u{202e}thing\n")),
            "The server refused: bad \u{fffd}thing",
        ),
        (
            Box::new(said("~R1\n", "")),
            "The server refused to create the session.",
        ),
    ];
    for (say, reason) in cases {
        let (fixture, _, _server, wire) = creating(cx).await;
        wire.say(&say, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(reason), "{reason}\n\n{texts}");
        assert!(!fixture.accessibility_tree(cx).contains('\u{202e}'));
        assert_eq!(fixture.says(0, cx), "Waiting for your answer…");
        assert_eq!(fixture.value_of("session-name", cx), "billing");
        assert_eq!(fixture.value_of("session-folder", cx), "~/billing");
        assert!(fixture.saved_tabs(cx).0.is_empty());
        assert_eq!(wire.polls(), 0, "{reason}");
    }
}

#[gpui_kit::test]
async fn another_try_goes_over_the_same_connection(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = creating(cx).await;
    assert!(has_connection(&server));
    wire.say(&said("~R1\n", "duplicate session: billing\n"), cx);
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

/// The tab was only for this session.
#[gpui_kit::test]
async fn without_another_try_the_tab_goes(cx: &mut TestAppContext) {
    for leave in ["escape", "session-cancel"] {
        let (fixture, _, _server, wire) = creating(cx).await;
        wire.say(&said("~NOFOLDER\n", ""), cx);
        match leave {
            "escape" => fixture.press(leave, cx),
            button => fixture.click(button, cx),
        }
        assert!(!fixture.has_dialog(cx), "{leave}");
        assert_eq!(fixture.tabs(cx), 0, "{leave}");
        assert!(wire.closed.get(), "{leave}");
    }
}

/// It would take the keyboard from another terminal.
#[gpui_kit::test]
async fn the_window_waits_until_its_tab_is_on_the_screen(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = creating(cx).await;
    fixture.shell(id, cx);
    wire.say(&said("~NOFOLDER\n", ""), cx);
    assert!(!fixture.has_dialog(cx));
    fixture.click_tab(0, cx);
    assert!(fixture.has("session-name", cx));
    // What was typed for the terminal must not send it, however long that takes.
    for key in ["l", "s", "enter"] {
        crate::double_click::let_pass(Duration::from_millis(400));
        fixture.press(key, cx);
    }
    assert!(fixture.has("session-name", cx));
    assert_eq!(wire.polls(), 0);
}

/// They count for the next connection, and this one is there already.
#[gpui_kit::test]
async fn bad_properties_do_not_stop_another_try(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = creating(cx).await;
    fixture.make_tall(cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-port", "70000", cx);
    wire.say(&said("~NOFOLDER\n", ""), cx);
    fixture.choose("session-create", cx);
    assert_eq!(wire.creations().len(), 1);
}

/// The connection can go while the window is open. Then another one creates the session.
#[gpui_kit::test]
async fn a_lost_connection_does_not_close_the_window(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = creating(cx).await;
    has_connection(&server);
    wire.say(&said("~NOFOLDER\n", ""), cx);
    fixture.lose(0, cx);
    assert!(fixture.has("session-name", cx));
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

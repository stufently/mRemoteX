//! The window for a new session.

use gpui_kit::{MouseButton, point};

use super::super::line::has_connection;
use super::creating::{created, creating};
use super::*;

/// "web-01" in the folder "EU", and the window of the button over the tree.
async fn server(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    let id = fixture.here(Some(folder), "web-01", port, cx);
    fixture.double_click_row("EU", cx);
    (fixture, id, server)
}

#[gpui_kit::test]
async fn a_bad_name_is_told_before_it_goes_out(cx: &mut TestAppContext) {
    let (fixture, _, server) = server(cx).await;
    fixture.new_session("", "", cx);
    crate::double_click::let_time_pass();
    fixture.click("session-create", cx);
    assert!(fixture.texts(cx).contains("Give the session a name."));
    for (name, problem) in [
        ("a.b", "A name cannot have \".\" there."),
        ("a:b", "A name cannot have \":\" there."),
        (r"a\b", "A name cannot have \"\\\" there."),
        ("$HOME", "A name cannot have \"$\" there."),
        ("a\u{1b}b", "A name cannot have \"\u{fffd}\" there."),
        (&"щ".repeat(101), "A name can have up to 100 characters."),
    ] {
        fixture.replace_text("session-name", name, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(problem), "{problem}\n\n{texts}");
        fixture.press("enter", cx);
        assert!(fixture.has("session-name", cx), "{problem}");
    }
    fixture.replace_text("session-name", "  billing ", cx);
    assert!(!fixture.has("session-problem", cx));
    assert!(!has_connection(&server) && fixture.tabs(cx) == 0);
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert!(wire.creations()[0].contains(" -s 'billing' "));
}

#[gpui_kit::test]
async fn a_folder_can_come_from_the_list(cx: &mut TestAppContext) {
    let (fixture, id, _server) = server(cx).await;
    fixture.new_session("billing", "", cx);
    assert!(!fixture.has("session-folders", cx), "there is none yet");
    fixture.press("escape", cx);
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| {
        for path in ["~/bil\u{202e}ling", "/srv/$x"] {
            workspace.remember_folder(id, path.into(), cx);
        }
    });
    fixture.new_session("billing", "/typed", cx);
    fixture.click("session-folders", cx);
    assert_eq!(fixture.menu(cx), ["/srv/$x", "~/bil\u{fffd}ling"]);
    fixture.choose_item("/srv/$x", cx);
    assert_eq!(fixture.value_of("session-folder", cx), "/srv/$x");
    fixture.choose("session-create", cx);
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert!(wire.creations()[0].contains("\nd='/srv/$x'\n"));
}

#[gpui_kit::test]
async fn enter_creates_but_not_at_once(cx: &mut TestAppContext) {
    let (fixture, _, server) = server(cx).await;
    for place in ["session-name", "session-folder", "run-claude"] {
        fixture.new_session("billing", "", cx);
        fixture.click(place, cx);
        // The Enter that has opened the window can still be on its way.
        fixture.press("enter", cx);
        assert!(fixture.has("session-name", cx), "{place}");
        crate::double_click::let_time_pass();
        fixture.hold_enter(cx);
        assert!(fixture.has("session-name", cx), "{place}: it is held");
        fixture.click_at(point(px(20.), px(780.)), MouseButton::Left, cx);
        assert_eq!(fixture.value_of("session-name", cx), "billing", "{place}");
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx) && fixture.tabs(cx) == 0, "{place}");
        assert!(!has_connection(&server), "{place}");

        fixture.new_session("billing", "", cx);
        fixture.click(place, cx);
        fixture.press_enter_later(cx);
        assert!(!fixture.has_dialog(cx), "{place}");
        assert_eq!(fixture.tabs(cx), 1, "{place}");
        let wire = fixture.wire(0, cx);
        fixture.event(0, SessionEvent::LoggedIn, cx);
        let types = wire.creations()[0].contains("'claude'");
        assert_eq!(types, place == "run-claude", "as it is on the screen");
        fixture.close_tab(0, cx);
        has_connection(&server);
    }
}

/// It is for one server, and says which.
#[gpui_kit::test]
async fn the_button_is_for_a_server(cx: &mut TestAppContext) {
    let (fixture, id, _server) = server(cx).await;
    assert!(
        fixture.is_off("tree-new-session", cx),
        "nothing is selected"
    );
    fixture.select("EU", cx);
    assert!(fixture.is_off("tree-new-session", cx));
    fixture.select("web-01", cx);
    fixture.click("tree-new-session", cx);
    assert!(fixture.texts(cx).contains("New session on web-01"));
    // It can be deleted while the window is open.
    fixture.type_into("session-name", "billing", cx);
    fixture.run(mrx_core::Command::Remove { id }, cx);
    fixture.choose("session-create", cx);
    assert_eq!(fixture.tabs(cx), 0);
    assert_eq!(
        fixture.problem(cx).as_deref(),
        Some(strings::SERVER_IS_GONE)
    );
}

/// The answer can come after the end of its server.
#[gpui_kit::test]
async fn a_deleted_server_has_no_last_folders(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = creating(cx).await;
    fixture.run(mrx_core::Command::Remove { id }, cx);
    wire.say(&created(0), cx);
    fixture.document(cx, |document| {
        assert!(document.session.folders.is_empty());
    });
}

//! Nobody knows whether the session was created. A second one must not come without a person.

use super::super::line::has_connection;
use super::again::LONG;
use super::creating::creating;
use super::ending::said;
use super::*;

const UNKNOWN: &str = "It is not known whether the session was created. Look in the tree.";

#[gpui_kit::test]
async fn it_is_never_created_twice(cx: &mut TestAppContext) {
    for what in [
        "too slow",
        "too long",
        "lost",
        "no reason",
        "closed",
        "garbled",
    ] {
        let (fixture, _, server, wire) = creating(cx).await;
        let (_other_server, port) = silent_server();
        let other = fixture.here(None, "web-02", port, cx);
        has_connection(&server);
        match what {
            "too slow" => wire.answer(Err(ExecError::Timeout), cx),
            "too long" => wire.answer(Err(ExecError::TooLong), cx),
            "lost" => fixture.lose(0, cx),
            "no reason" => {
                // The connection can still say why.
                wire.answer(Err(ExecError::Lost), cx);
                assert_eq!(fixture.state(0, cx), "connecting");
                fixture.wait(Duration::from_secs(3), cx);
            }
            "closed" => fixture.event(0, SessionEvent::Closed { exit_status: None }, cx),
            _ => wire.say(&said("~<812~17983", ""), cx),
        }
        assert_eq!(fixture.reasons(cx), [UNKNOWN], "{what}");
        assert_eq!(fixture.says(0, cx), UNKNOWN, "{what}: no countdown");
        assert!(wire.closed.get(), "{what}");
        assert!(!fixture.last_line(0, cx).contains("try again"), "{what}");
        // Neither time nor another tab nor the next start repeats it.
        fixture.wait(LONG, cx);
        fixture.open_server(other, cx);
        fixture.click_tab(0, cx);
        assert!(!fixture.has_dialog(cx), "{what}");
        let (tabs, active) = fixture.saved_tabs(cx);
        assert!(tabs == [mrx_core::SavedTab::Server(other)], "{what}");
        assert_eq!(active, Some(0), "{what}");
        fixture.close_tab(1, cx);
        assert!(!has_connection(&server), "{what}");
    }
}

/// Who wants another try sees first what the last one was.
#[gpui_kit::test]
async fn a_person_can_create_another_one(cx: &mut TestAppContext) {
    let (fixture, _, server, _) = creating(cx).await;
    fixture.lose(0, cx);
    has_connection(&server);
    for way in ["enter", "connect-tab"] {
        match way {
            "enter" => fixture.press_enter_later(cx),
            button => fixture.click(button, cx),
        }
        assert_eq!(fixture.value_of("session-name", cx), "billing", "{way}");
        assert!(fixture.texts(cx).contains(UNKNOWN), "{way}");
        assert!(!has_connection(&server), "{way}");
        crate::double_click::let_time_pass();
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx), "{way}");
        assert_eq!(fixture.reasons(cx), [UNKNOWN], "the tab still says it");
    }
    fixture.click("connect-tab", cx);
    fixture.choose("session-create", cx);
    assert!(has_connection(&server));
    let wire = fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert_eq!((wire.creations().len(), fixture.tabs(cx)), (1, 1));
}

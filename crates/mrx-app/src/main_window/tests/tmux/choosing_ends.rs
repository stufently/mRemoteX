//! What closes the list of the sessions, and what does not answer it.

use gpui_kit::test::TestEventExt as _;

use super::super::line::has_connection;
use super::choosing::{asked, choosing, two};
use super::*;
use crate::double_click::{let_pass, let_time_pass};

#[gpui_kit::test]
async fn without_a_choice_the_tab_goes(cx: &mut TestAppContext) {
    for leave in ["escape", "choose-cancel"] {
        let (fixture, _, _server, wire) = asked(cx).await;
        let_time_pass();
        match leave {
            "escape" => fixture.press(leave, cx),
            button => fixture.click(button, cx),
        }
        assert!(!fixture.has_dialog(cx), "{leave}");
        assert_eq!(fixture.tabs(cx), 0, "{leave}");
        assert!(wire.closed.get(), "{leave}");
        assert_eq!((wire.shells.get(), wire.programs()), (0, 0), "{leave}");
    }
}

/// The list is about something that is not there any more.
#[gpui_kit::test]
async fn the_list_closes_with_its_reason(cx: &mut TestAppContext) {
    let lost = "Disconnected: the connection was lost";
    for (what, reason) in [
        ("the tab", None),
        ("the connection", Some(lost)),
        ("the server", Some(strings::SERVER_IS_GONE)),
        ("the port", Some(strings::ACCOUNT_CHANGED)),
        ("the user", Some(strings::ACCOUNT_CHANGED)),
    ] {
        let (fixture, id, server, wire) = asked(cx).await;
        has_connection(&server);
        match what {
            "the tab" => fixture.close_tab(0, cx),
            "the connection" => fixture.lose(0, cx),
            "the server" => drop(fixture.run(mrx_core::Command::Remove { id }, cx)),
            "the port" => fixture.set(id, cx, |own| own.port = Some(1)),
            _ => fixture.set(id, cx, |own| own.user = Some("root".into())),
        }
        fixture.look_twice(cx);
        assert!(!fixture.has_dialog(cx), "{what}");
        assert!(wire.closed.get(), "{what}");
        let reasons = fixture.reasons(cx);
        assert_eq!(reasons.len(), usize::from(reason.is_some()), "{what}");
        if let Some(reason) = reason {
            assert!(reasons[0].starts_with(reason), "{what}: {reasons:?}");
        }
        // Nobody comes back without a person.
        fixture.wait(Duration::from_secs(5), cx);
        assert!(!has_connection(&server), "{what}");
        assert_eq!((wire.shells.get(), wire.programs()), (0, 0), "{what}");
    }
}

/// The document can change a moment before the click, without a look at it in between.
#[gpui_kit::test]
async fn a_choice_counts_only_for_the_same_account(cx: &mut TestAppContext) {
    for choice in ["billing", "New shell"] {
        let (fixture, id, _server, wire) = asked(cx).await;
        let_time_pass();
        fixture.set(id, cx, |own| own.user = Some("root".into()));
        fixture.pick(choice, cx);
        assert_eq!(fixture.reasons(cx), [strings::ACCOUNT_CHANGED], "{choice}");
        assert!(wire.closed.get() && !fixture.has_dialog(cx), "{choice}");
        let nothing = (wire.shells.get(), wire.programs(), wire.polls());
        assert_eq!(nothing, (0, 0, 0), "{choice}");
    }
}

/// A connection can go at every step before the choice.
#[gpui_kit::test]
async fn a_loss_before_the_list_ends_the_tab(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = choosing(cx).await;
    has_connection(&server);
    fixture.lose(0, cx);
    assert_eq!(fixture.state(0, cx), "ended");
    wire.find(&two(), cx);
    fixture.wait(Duration::from_secs(5), cx);
    assert!(!fixture.has_dialog(cx) && !has_connection(&server));
    assert_eq!((wire.shells.get(), wire.programs()), (0, 0));
}

/// The usual way to a session has its question.
#[gpui_kit::test]
async fn a_session_that_can_end_is_asked_about(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = asked(cx).await;
    let_time_pass();
    fixture.pick("billing", cx);
    let ends = Tmux {
        destroy_unattached: "on",
        ..two()
    };
    wire.find(&ends, cx);
    fixture.look_twice(cx);
    assert_eq!(wire.programs(), 0);
    fixture.choose("tmux-agree", cx);
    wire.find(&ends, cx);
    assert_eq!(wire.programs(), 1);
}

/// The list comes by itself, so keys and clicks can be meant for something else.
#[gpui_kit::test]
async fn nothing_is_chosen_by_accident(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = asked(cx).await;
    let nothing = |what: &str, cx: &mut TestAppContext| {
        assert!(fixture.has_dialog(cx), "{what}");
        let done = (wire.shells.get(), wire.programs(), wire.polls());
        assert_eq!(done, (0, 0, 0), "{what}");
        assert_eq!(fixture.tabs(cx), 1, "{what}");
    };
    for key in ["l", "s", "tab", "enter", "space", "escape"] {
        fixture.press(key, cx);
        let_pass(Duration::from_millis(400));
        nothing(key, cx);
    }
    fixture.pick("billing", cx);
    nothing("a click that was on its way", cx);

    let (fixture, _, _server, wire) = asked(cx).await;
    let_time_pass();
    for key in ["enter", "space"] {
        fixture.press(key, cx);
        fixture.window(cx, |window, cx| {
            window.key_down(key, true, cx);
            window.key_up(key, cx);
        });
        assert!(fixture.has_dialog(cx), "{key}: no button has the keyboard");
    }
    assert_eq!((wire.shells.get(), wire.polls()), (0, 0));
    // The keyboard is enough for a choice.
    fixture.press("tab", cx);
    fixture.press("tab", cx);
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(wire.polls(), 1);
    wire.find(&two(), cx);
    assert!(wire.programs.borrow()[0].contains("attach-session -t $7'"));
}

/// What is typed in a field stays there, and another tab keeps the keyboard.
#[gpui_kit::test]
async fn the_list_waits_for_its_moment(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = choosing(cx).await;
    fixture.click("tree-search", cx);
    wire.find(&two(), cx);
    fixture.look_twice(cx);
    assert!(!fixture.has_dialog(cx));
    fixture.window(cx, |window, cx| window.input("web", cx));
    assert_eq!(fixture.value_of("tree-search", cx), "web");
    let (_other_server, port) = silent_server();
    fixture.quick("connect", port, cx);
    let other = fixture.wire(1, cx);
    fixture.event(1, SessionEvent::Connected, cx);
    fixture.look_twice(cx);
    assert!(!fixture.has_dialog(cx));
    fixture.press("x", cx);
    assert_eq!(other.sent(), "x");
    fixture.click_tab(0, cx);
    fixture.look_twice(cx);
    assert!(fixture.has_dialog(cx));
}

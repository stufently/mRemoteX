//! The poll after the end of the client, when another one still has the only place on the
//! connection.

use super::*;

const NO_ROOM: Answer = Err(ExecError::NoChannel);
const SHORT: Duration = Duration::from_secs(1);
const UNKNOWN: &str = "tmux has ended. It is not known whether the session is still there.";

/// The client has ended, and the first poll has found no room.
async fn without_room(cx: &mut TestAppContext) -> (Fixture, TcpListener, Wire) {
    let (fixture, _, server, wire) = shown(cx).await;
    let exit_status = Some(0);
    fixture.event(0, SessionEvent::Exited { exit_status }, cx);
    wire.answer(NO_ROOM, cx);
    assert_eq!(fixture.state(0, cx), "connecting");
    (fixture, server, wire)
}

#[gpui_kit::test]
async fn a_poll_without_room_is_sent_once_more(cx: &mut TestAppContext) {
    let billing = Tmux::new(&[(3, "billing")]);
    for (answer, reason) in [(Some(billing), "Detached."), (None, UNKNOWN)] {
        let (fixture, _server, wire) = without_room(cx).await;
        fixture.wait(SHORT - Duration::from_millis(1), cx);
        assert_eq!(wire.polls(), 0, "the other one needs a moment");
        fixture.wait(Duration::from_millis(1), cx);
        match answer {
            Some(tmux) => wire.find(&tmux, cx),
            None => wire.answer(NO_ROOM, cx),
        }
        assert_eq!(fixture.reasons(cx), [reason]);
        fixture.wait(SHORT * 5, cx);
        assert_eq!(wire.polls(), 0, "{reason}");
    }
}

#[gpui_kit::test]
async fn nothing_is_sent_for_a_tab_that_has_gone_on(cx: &mut TestAppContext) {
    for what in ["closed", "connects anew"] {
        let (fixture, _server, old) = without_room(cx).await;
        let mut new = None;
        if what == "closed" {
            fixture.close_tab(0, cx);
        } else {
            fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
            fixture.press_enter_later(cx);
            new = Some(fixture.wire(0, cx));
        }
        fixture.wait(SHORT * 5, cx);
        assert_eq!(old.polls(), 0, "{what}");
        assert_eq!(new.map_or(0, |wire| wire.polls()), 0, "{what}");
    }
}

/// Nothing else can be on a new connection, so there a refusal is meant.
#[gpui_kit::test]
async fn the_first_poll_is_not_repeated(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.answer(NO_ROOM, cx);
    assert_eq!(fixture.state(0, cx), "ended");
    fixture.wait(SHORT * 5, cx);
    assert_eq!(wire.polls(), 0);
}

/// It shows nothing any more, and says so in a moment. The session is wanted now.
#[gpui_kit::test]
async fn a_tab_that_checks_does_not_take_its_session(cx: &mut TestAppContext) {
    let billing = Tmux::new(&[(3, "billing")]);
    for way in ["the tree", "the list"] {
        let (fixture, _, _server, old) = shown(cx).await;
        let exit_status = Some(0);
        fixture.event(0, SessionEvent::Exited { exit_status }, cx);
        assert_eq!((fixture.state(0, cx), old.polls()), ("connecting", 1));
        let new = if way == "the tree" {
            let row = fixture.rows(cx).pop().unwrap();
            fixture.double_click_row(&row, cx);
            assert_eq!(fixture.tabs(cx), 2, "{way}");
            let new = fixture.wire(1, cx);
            fixture.event(1, SessionEvent::LoggedIn, cx);
            new
        } else {
            fixture.show_sessions_first(cx);
            fixture.double_click_row("web-01", cx);
            let new = fixture.wire(1, cx);
            fixture.event(1, SessionEvent::LoggedIn, cx);
            new.find(&billing, cx);
            fixture.look_twice(cx);
            crate::double_click::let_time_pass();
            fixture.pick("billing", cx);
            new
        };
        assert_eq!(
            (fixture.tabs(cx), fixture.active(cx)),
            (2, Some(1)),
            "{way}"
        );
        old.find(&billing, cx);
        assert_eq!(fixture.states(cx), ["ended", "connecting"], "{way}");
        assert!(!new.closed.get(), "{way}");
        new.find(&billing, cx);
        assert_eq!(new.programs(), 1, "{way}");
        fixture.event(1, SessionEvent::Connected, cx);
        // The tree wants to know the sessions too, and from now on this is their tab.
        new.find(&billing, cx);
        fixture.double_click_row("billing, open", cx);
        assert_eq!(
            (fixture.tabs(cx), fixture.active(cx)),
            (2, Some(1)),
            "{way}"
        );
    }
}

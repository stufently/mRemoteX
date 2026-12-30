//! Others who look at the session see another pane, too, so the user is asked before.

use super::going::{CODEX, OURS, alone, on_screen, two};
use super::listed::listed;
use super::*;

const QUESTION: &str = "Other people see this session. Switch it to this agent for them, too?";

fn with_others(mut tmux: Tmux) -> Tmux {
    tmux.clients.push((99, 3));
    tmux
}

impl Fixture {
    fn is_asked_to_switch(&self, cx: &mut TestAppContext) -> bool {
        self.has_dialog(cx) && self.texts(cx).contains(QUESTION)
    }
}

#[gpui_kit::test]
async fn a_no_changes_nothing(cx: &mut TestAppContext) {
    let (fixture, _, _server, [wire, client]) = on_screen(&with_others(two()), cx).await;
    fixture.show_tab(0, cx);
    for no in ["enter", "escape", "ask-cancel"] {
        fixture.double_click_row(CODEX, cx);
        assert!(fixture.is_asked_to_switch(cx), "{no}");
        match no {
            "ask-cancel" => fixture.choose(no, cx),
            key => fixture.press(key, cx),
        }
        assert!(!fixture.has_dialog(cx), "{no}");
        assert_eq!((wire.polls(), client.polls()), (0, 0), "{no}");
        assert_eq!(fixture.active(cx), Some(0), "{no}");
    }
    fixture.double_click_row(CODEX, cx);
    fixture.choose("agent-agree", cx);
    assert_eq!(wire.wanted_pane(), Some(301));
    assert_eq!(fixture.active(cx), Some(1));
}

#[gpui_kit::test]
async fn a_closed_session_asks_before_it_opens(cx: &mut TestAppContext) {
    let tmux = with_others(alone());
    let (fixture, _, _server, _wire) = listed(&tmux, cx).await;
    fixture.double_click_row(CODEX, cx);
    assert!(fixture.is_asked_to_switch(cx));
    fixture.press("escape", cx);
    assert_eq!(fixture.tabs(cx), 1);
    fixture.double_click_row(CODEX, cx);
    fixture.choose("agent-agree", cx);
    assert_eq!(fixture.tabs(cx), 2);
    let client = fixture.wire(1, cx);
    fixture.event(1, SessionEvent::LoggedIn, cx);
    client.find(&tmux, cx);
    assert!(!fixture.has_dialog(cx), "it has been answered");
    assert_eq!(client.pane_of_client(), Some(301));
}

/// The list of the sessions can be old. What tmux says after the login counts.
#[gpui_kit::test]
async fn somebody_who_came_meanwhile_counts(cx: &mut TestAppContext) {
    for agrees in [false, true] {
        let (fixture, _, _server, _wire) = listed(&alone(), cx).await;
        fixture.double_click_row(CODEX, cx);
        assert!(!fixture.has_dialog(cx));
        let client = fixture.wire(1, cx);
        fixture.event(1, SessionEvent::LoggedIn, cx);
        client.find(&with_others(alone()), cx);
        fixture.wait(QUESTION_TICK * 2, cx);
        assert!(fixture.is_asked_to_switch(cx));
        assert_eq!(client.programs(), 0);
        if !agrees {
            crate::double_click::let_time_pass();
            fixture.press("escape", cx);
            assert_eq!(client.programs(), 0);
            assert!(client.closed.get());
            assert_eq!(fixture.state(1, cx), "ended");
            continue;
        }
        fixture.choose("tmux-agree", cx);
        fixture.wait(QUESTION_TICK * 2, cx);
        client.find(&with_others(alone()), cx);
        assert_eq!(client.pane_of_client(), Some(301));

        // That was for this time only.
        fixture.lose(1, cx);
        fixture.double_click_row(CODEX, cx);
        assert_eq!(fixture.tabs(cx), 2);
        let client = fixture.wire(1, cx);
        fixture.event(1, SessionEvent::LoggedIn, cx);
        client.find(&with_others(alone()), cx);
        assert_eq!(client.programs(), 0);
    }
}

/// Nobody is asked for the session itself: that switches nothing.
#[gpui_kit::test]
async fn the_session_opens_without_that_question(cx: &mut TestAppContext) {
    let tmux = with_others(alone());
    let (fixture, _, _server, _wire) = listed(&tmux, cx).await;
    let row = fixture.rows(cx)[1].clone();
    let (_, client) = fixture.client(&row, OURS, &tmux, cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(client.pane_of_client(), None);
}

/// Much can change while the question is open.
#[gpui_kit::test]
async fn another_login_switches_nothing(cx: &mut TestAppContext) {
    let (fixture, id, _server, [wire, client]) = on_screen(&with_others(two()), cx).await;
    fixture.double_click_row(CODEX, cx);
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    let other = fixture.shell(id, cx);
    other.find(&with_others(two()), cx);
    fixture.choose("agent-agree", cx);
    assert_eq!((wire.polls(), client.polls(), other.polls()), (0, 0, 0));
    assert!(fixture.is_told("The pane of the agent was not shown", cx));
}

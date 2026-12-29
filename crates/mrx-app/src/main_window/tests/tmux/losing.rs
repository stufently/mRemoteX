//! Settings of tmux that end a session with its last window: the user has to agree first.

use super::again::LONG;
use super::*;

const WARNING: &str = "tmux on this server ends the session when the last window on it closes.";
const PERHAPS: &str = "tmux on this server can end the session when the last window on it closes.";

fn tmux(destroy_unattached: &'static str, exit_unattached: &'static str) -> Tmux {
    Tmux {
        destroy_unattached,
        exit_unattached,
        ..Tmux::new(&[(3, "billing")])
    }
}

impl Fixture {
    /// Connects again after a loss, up to the answer of tmux. Only a tab that is over already
    /// needs a person for that.
    fn connect_again(&self, tmux: &Tmux, cx: &mut TestAppContext) -> Wire {
        if self.state(0, cx) == "ended" {
            self.press_enter_later(cx);
        } else {
            self.lose(0, cx);
            self.wait(LONG, cx);
        }
        assert_eq!(self.state(0, cx), "connecting");
        let wire = self.wire(0, cx);
        self.event(0, SessionEvent::LoggedIn, cx);
        wire.find(tmux, cx);
        self.frame(cx);
        wire
    }

    /// The question can have been open for long, so tmux is asked once more.
    fn consent(&self, wire: &Wire, now: &Tmux, cx: &mut TestAppContext) {
        self.choose("tmux-agree", cx);
        assert!(!self.has_dialog(cx));
        cx.executor().advance_clock(QUESTION_TICK * 2);
        cx.run_until_parked();
        assert_eq!((wire.polls(), wire.programs()), (1, 0));
        wire.find(now, cx);
        self.frame(cx);
    }

    fn is_asked(&self, cx: &mut TestAppContext) -> bool {
        // One that is closed can still fade away.
        let asked = self.has("tmux-agree", cx) && self.has_dialog(cx);
        assert!(!asked || self.warns(WARNING, cx) || self.warns(PERHAPS, cx));
        asked
    }

    fn warns(&self, text: &str, cx: &mut TestAppContext) -> bool {
        self.texts(cx).contains(text)
    }
}

#[gpui_kit::test]
async fn a_consent_counts_for_the_settings_it_was_about(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = opened(cx).await;
    let port = server.local_addr().unwrap().port();
    fixture.event(0, SessionEvent::LoggedIn, cx);
    // Every value but "off".
    wire.find(&tmux("keep-last", "off"), cx);
    assert!(fixture.is_asked(cx));
    assert!(
        fixture
            .texts(cx)
            .contains(&format!("billing on admin@127.0.0.1:{port}"))
    );
    assert_eq!(wire.programs(), 0);
    // Too fast: it has only just appeared.
    fixture.click("tmux-agree", cx);
    assert_eq!(wire.programs(), 0);
    fixture.consent(&wire, &tmux("keep-last", "off"), cx);
    assert_eq!((wire.polls(), wire.programs()), (0, 1));
    fixture.event(0, SessionEvent::Connected, cx);

    let wire = fixture.connect_again(&tmux("on", "off"), cx);
    assert!(!fixture.is_asked(cx));
    assert_eq!(wire.programs(), 1);
    // Somebody has turned on the other one.
    let wire = fixture.connect_again(&tmux("on", "1"), cx);
    assert!(fixture.is_asked(cx));
    assert_eq!(wire.programs(), 0);
    fixture.consent(&wire, &tmux("on", "1"), cx);
    assert_eq!(wire.programs(), 1);
    let wire = fixture.connect_again(&tmux("on", "on"), cx);
    assert!(!fixture.is_asked(cx));
    assert_eq!(wire.programs(), 1);
}

/// tmux did not say whether it ends with its last window, so nobody may claim that it does.
#[gpui_kit::test]
async fn an_unknown_setting_is_asked_about(cx: &mut TestAppContext) {
    for (destroy, exit, text) in [
        ("off", "", PERHAPS),
        ("on", "", WARNING),
        ("off", "on", WARNING),
    ] {
        let (fixture, _, _server, wire) = opened(cx).await;
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.find(&tmux(destroy, exit), cx);
        assert!(fixture.is_asked(cx));
        for other in [WARNING, PERHAPS] {
            assert_eq!(fixture.warns(other, cx), other == text, "{destroy} {exit}");
        }
        assert_eq!(wire.programs(), 0);
    }
}

/// Somebody who has agreed to "can end" does not know yet that it does.
#[gpui_kit::test]
async fn a_consent_to_perhaps_is_none_to_surely(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&tmux("off", ""), cx);
    fixture.consent(&wire, &tmux("off", ""), cx);
    assert_eq!(wire.programs(), 1);
    let wire = fixture.connect_again(&tmux("off", "on"), cx);
    assert!(fixture.is_asked(cx) && fixture.warns(WARNING, cx));
    assert_eq!(wire.programs(), 0);
}

#[gpui_kit::test]
async fn what_has_changed_under_the_question_counts(cx: &mut TestAppContext) {
    let anew = Tmux {
        start: 1_798_300_777,
        ..tmux("on", "off")
    };
    for (now, is_there) in [(tmux("on", "on"), true), (anew, false)] {
        let (fixture, _, _server, wire) = opened(cx).await;
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.find(&tmux("on", "off"), cx);
        fixture.consent(&wire, &now, cx);
        assert_eq!((wire.polls(), wire.programs()), (0, 0));
        if is_there {
            assert!(fixture.is_asked(cx));
            cx.executor().advance_clock(TICK);
            fixture.frame(cx);
            fixture.consent(&wire, &now, cx);
            assert_eq!(wire.programs(), 1);
        } else {
            assert!(!fixture.is_asked(cx));
            let reason = "The session \"billing\" has ended.";
            assert_eq!(fixture.reasons(cx), [reason]);
        }
    }
}

#[gpui_kit::test]
async fn a_refusal_closes_the_connection(cx: &mut TestAppContext) {
    for no in ["escape", "enter", "ask-cancel"] {
        let (fixture, _, _server, wire) = opened(cx).await;
        fixture.event(0, SessionEvent::LoggedIn, cx);
        wire.find(&tmux("off", "on"), cx);
        assert!(fixture.is_asked(cx), "{no}");
        match no {
            "ask-cancel" => fixture.choose(no, cx),
            key => {
                crate::double_click::let_time_pass();
                fixture.press(key, cx);
            }
        }
        assert!(wire.closed.get(), "{no}");
        assert_eq!((wire.programs(), wire.polls()), (0, 0), "{no}");
        let reason = "Not connected: the session was left alone.";
        assert_eq!(fixture.reasons(cx), [reason]);
        let wire = fixture.connect_again(&tmux("off", "on"), cx);
        assert!(fixture.is_asked(cx), "{no}: it was no consent");
        assert_eq!(wire.programs(), 0);
    }
}

/// What somebody types into another dialog must not end up in the question.
#[gpui_kit::test]
async fn the_question_waits_for_other_dialogs(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = opened(cx).await;
    fixture.click("settings", cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&tmux("on", "off"), cx);
    assert!(!fixture.is_asked(cx));
    fixture.press("escape", cx);
    assert!(!wire.closed.get(), "this was for the other dialog");
    cx.executor().advance_clock(QUESTION_TICK * 2);
    cx.run_until_parked();
    assert!(fixture.is_asked(cx));

    // Nobody waits for the answer any more.
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    assert!(!fixture.is_asked(cx));
    cx.executor().advance_clock(TICK);
    let wire = fixture.connect_again(&tmux("on", "off"), cx);
    assert!(fixture.is_asked(cx));
    fixture.update(cx, |main, window, cx| main.close_tab(0, window, cx));
    assert!(!fixture.is_asked(cx));
    assert!(wire.closed.get());
    assert_eq!(wire.programs(), 0);
}

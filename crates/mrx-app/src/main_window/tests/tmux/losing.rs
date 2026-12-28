//! Settings of tmux that end a session with its last window: the user has to agree first.

use super::*;

const WARNING: &str = "tmux on this server ends the session when the last window on it closes.";

fn tmux(destroy_unattached: &'static str, exit_unattached: &'static str) -> Tmux {
    Tmux {
        destroy_unattached,
        exit_unattached,
        ..Tmux::new(&[(3, "billing")])
    }
}

impl Fixture {
    /// Connects again after a loss, up to the answer of tmux.
    fn connect_again(&self, tmux: &Tmux, cx: &mut TestAppContext) -> Wire {
        self.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
        self.press_enter_later(cx);
        let wire = self.wire(0, cx);
        self.event(0, SessionEvent::LoggedIn, cx);
        wire.find(tmux, cx);
        self.frame(cx);
        wire
    }

    fn is_asked(&self, cx: &mut TestAppContext) -> bool {
        // One that is closed can still fade away.
        let asked = self.has("tmux-agree", cx) && self.has_dialog(cx);
        assert!(!asked || self.texts(cx).contains(WARNING));
        asked
    }
}

#[gpui_kit::test]
async fn a_consent_counts_for_the_settings_it_was_about(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    // Every value but "off".
    wire.find(&tmux("keep-last", "off"), cx);
    assert!(fixture.is_asked(cx));
    assert!(fixture.texts(cx).contains("billing"));
    assert_eq!(wire.programs(), 0);
    // Too fast: it has only just appeared.
    fixture.click("tmux-agree", cx);
    assert_eq!(wire.programs(), 0);
    fixture.choose("tmux-agree", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(wire.programs(), 1);
    fixture.event(0, SessionEvent::Connected, cx);

    let wire = fixture.connect_again(&tmux("on", "off"), cx);
    assert!(!fixture.is_asked(cx));
    assert_eq!(wire.programs(), 1);
    // Somebody has turned on the other one.
    let wire = fixture.connect_again(&tmux("on", "1"), cx);
    assert!(fixture.is_asked(cx));
    assert_eq!(wire.programs(), 0);
    fixture.choose("tmux-agree", cx);
    assert_eq!(wire.programs(), 1);
    let wire = fixture.connect_again(&tmux("on", "on"), cx);
    assert!(!fixture.is_asked(cx));
    assert_eq!(wire.programs(), 1);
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
            key => fixture.press(key, cx),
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

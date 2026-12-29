//! A question that nobody sees stands in the way of the other tabs of its server.

use super::super::asking::{answer_of, is_waiting, password};
use super::super::line::has_connection;
use super::again::{LONG, SECOND};
use super::turns::{TURN, lost};
use super::*;
use crate::double_click::let_time_pass;

const LOST: &str = "Connection lost";
const WAITS: &str = "Waiting for your answer…";

/// The server has said nothing about the password. Only the tab that has asked would ask the same
/// all night.
#[gpui_kit::test]
async fn a_loss_before_the_answer_stops_no_other_tab(cx: &mut TestAppContext) {
    for is_seen in [false, true] {
        let (fixture, [first, _second]) = lost(cx).await;
        let shown = if is_seen { 0 } else { 2 };
        fixture.update(cx, |main, window, cx| main.select_tab(shown, window, cx));
        let _answer = fixture.login_asks(0, password(false), cx);
        assert_eq!(fixture.has_dialog(cx), is_seen);
        assert!(has_connection(&first));
        assert_eq!(fixture.says(1, cx), TURN);

        fixture.lose(0, cx);
        assert_eq!(fixture.states(cx)[..2], ["ended", "connecting"]);
        assert!(has_connection(&first));
        // It is the turn of nobody else, and the first tab does not want one.
        fixture.wire(1, cx);
        fixture.event(1, SessionEvent::LoggedIn, cx);
        for _ in 0..10 {
            fixture.wait(LONG, cx);
        }
        assert_eq!(fixture.says(0, cx), LOST);
        assert!(!has_connection(&first));
        if is_seen {
            // The window that has lost its login.
            let_time_pass();
            fixture.press("escape", cx);
        }
        fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
        fixture.press_enter_later(cx);
        assert_eq!(fixture.state(0, cx), "connecting", "a person may");
    }
}

impl Fixture {
    /// The server of this tab has a key that nobody has seen.
    fn key_asks(&self, index: usize, cx: &mut TestAppContext) -> oneshot::Receiver<bool> {
        let answer = self.update(cx, |main, _, _| {
            let tab = main.tabs.iter().nth(index).unwrap().id;
            main.prompt.of_tab(tab).ask(HostKeyQuestion {
                host: HostId::new("web-01", 22),
                algorithm: "ssh-ed25519".into(),
                fingerprint: "SHA256:A".into(),
            })
        });
        self.frame(cx);
        answer
    }
}

#[gpui_kit::test]
async fn the_tab_on_the_screen_asks_first(cx: &mut TestAppContext) {
    let (fixture, [first, _second]) = lost(cx).await;
    let mut hidden = fixture.login_asks(0, password(false), cx);
    assert!(is_waiting(&mut hidden));
    assert_eq!(fixture.says(0, cx), WAITS);
    assert!(has_connection(&first));

    fixture.update(cx, |main, window, cx| main.select_tab(1, window, cx));
    assert!(!is_waiting(&mut hidden), "nobody can answer it any more");
    assert_eq!(fixture.states(cx)[..2], ["ended", "connecting"]);
    assert_eq!(fixture.says(0, cx), "Waiting for another login.");
    assert!(has_connection(&first));
    let mut answer = fixture.login_asks(1, password(false), cx);
    assert!(fixture.texts(cx).contains("Tab 2: invoices"));
    // A look at the first tab changes nothing while the window is open.
    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    fixture.wait(SECOND, cx);
    assert!(is_waiting(&mut answer));
    assert_eq!(fixture.states(cx)[..2], ["ended", "connecting"]);

    let_time_pass();
    fixture.type_into("login-answer", "s3cret", cx);
    fixture.choose("login-submit", cx);
    assert_eq!(answer_of(&mut answer), Some(vec!["s3cret".to_owned()]));
    // The answer is on its way: this login is not broken off.
    fixture.wait(SECOND, cx);
    assert_eq!(fixture.states(cx)[..2], ["ended", "connecting"]);
    fixture.wire(1, cx);
    fixture.event(1, SessionEvent::LoggedIn, cx);
    assert_eq!(fixture.state(0, cx), "connecting", "it is next, by itself");
    let mut again = fixture.login_asks(0, password(false), cx);
    assert!(
        fixture.has_dialog(cx) && is_waiting(&mut again),
        "it asks for itself"
    );
}

/// The person is there already when the pause of the tab is over.
#[gpui_kit::test]
async fn a_pause_that_ends_on_the_screen_asks_first_too(cx: &mut TestAppContext) {
    let (fixture, _servers) = lost(cx).await;
    fixture.wire(0, cx);
    fixture.event(0, SessionEvent::LoggedIn, cx);
    assert_eq!(fixture.state(1, cx), "connecting");
    fixture.lose(0, cx);
    fixture.wait(LONG, cx);
    assert_eq!(fixture.says(0, cx), TURN);
    // Now the second one asks in the background, about the key of the server.
    fixture.lose(1, cx);
    assert_eq!(fixture.state(0, cx), "connecting");
    fixture.update(cx, |main, window, cx| main.select_tab(1, window, cx));
    let mut trust = fixture.key_asks(0, cx);
    assert_eq!(fixture.says(0, cx), WAITS);
    assert!(no_answer(&mut trust) && !fixture.has_dialog(cx));
    fixture.wait(LONG, cx);
    assert_eq!(fixture.states(cx)[..2], ["ended", "connecting"]);
    assert!(!no_answer(&mut trust), "nobody can answer it any more");

    // This one is on the screen, and a look at the first tab does not take it away.
    let mut trust = fixture.key_asks(1, cx);
    assert!(fixture.has_dialog(cx));
    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    fixture.wait(SECOND, cx);
    assert!(no_answer(&mut trust) && fixture.has_dialog(cx));
    assert_eq!(fixture.states(cx)[..2], ["ended", "connecting"]);
}

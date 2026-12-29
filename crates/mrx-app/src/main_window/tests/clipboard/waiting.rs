//! What becomes of a question that nobody has answered yet.

use super::*;
use crate::password_clipboard::tests::FakeClipboard;
use crate::workspace::copying::CLEAR_AFTER;

#[gpui_kit::test]
async fn a_question_goes_with_its_connection(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        id,
        _server,
        ..
    } = stand(cx).await;
    fixture.copies(0, "first", cx);
    // The end alone changes nothing: the text is there.
    fixture.event(0, SessionEvent::Closed { exit_status: None }, cx);
    assert!(fixture.wants_to_copy(cx));
    // Nobody has seen this one before the next login.
    fixture.sends(0, &sequence("late"), cx);
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    fixture.press_enter_later(cx);
    assert_eq!(fixture.state(0, cx), "connecting");
    assert!(!fixture.wants_to_copy(cx));
    fixture.attach(0, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.look(cx);
    assert!(!fixture.wants_to_copy(cx) && copied(&clipboard).is_empty());

    fixture.copies(0, "second", cx);
    assert!(fixture.wants_to_copy(cx));
    // "Not now" is about this login only.
    fixture.choose(NOT_NOW, cx);
    fixture.event(0, SessionEvent::Closed { exit_status: None }, cx);
    fixture.set(id, cx, |own| own.user = Some("admin".into()));
    fixture.press_enter_later(cx);
    fixture.attach(0, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.copies(0, "third", cx);
    assert!(fixture.wants_to_copy(cx));
    fixture.close_tab(0, cx);
    assert!(!fixture.wants_to_copy(cx));
    fixture.look(cx);
    assert!(copied(&clipboard).is_empty());
    assert!(fixture.saved_answers(cx).is_empty());
}

/// The answer is for the login that has asked.
#[gpui_kit::test]
async fn a_changed_server_does_not_get_the_answer(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        id,
        _server,
        ..
    } = stand(cx).await;
    fixture.copies(0, "first", cx);
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    fixture.choose(ALLOW, cx);
    assert_eq!(copied(&clipboard), ["first"]);
    let users = fixture.saved_answers(cx);
    let users: Vec<_> = users.iter().map(|(account, _)| &account.user).collect();
    assert_eq!(users, ["admin"]);
    fixture.connected(id, cx);
    fixture.copies(1, "second", cx);
    assert!(fixture.wants_to_copy(cx) && copied(&clipboard).is_empty());
}

#[gpui_kit::test]
async fn one_answer_is_enough_for_all_tabs_of_a_login(cx: &mut TestAppContext) {
    for (button, expected) in [(ALLOW, vec!["second"]), (NEVER, vec![])] {
        let Stand {
            fixture,
            clipboard,
            id,
            _server,
            ..
        } = stand(cx).await;
        fixture.copies(0, "first", cx);
        fixture.connected(id, cx);
        fixture.copies(1, "second", cx);
        fixture.choose(button, cx);
        fixture.click_tab(0, cx);
        assert!(!fixture.wants_to_copy(cx), "{button}");
        fixture.look(cx);
        // The first text is old by now.
        assert_eq!(copied(&clipboard), expected, "{button}");
    }
}

/// The window looks for a new text only from time to time.
#[gpui_kit::test]
async fn the_last_text_counts_at_the_answer(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        _server,
        ..
    } = stand(cx).await;
    fixture.copies(0, "first", cx);
    crate::double_click::let_time_pass();
    fixture.sends(0, &sequence("second"), cx);
    fixture.click(ALLOW, cx);
    assert_eq!(copied(&clipboard), ["second"]);
    fixture.look(cx);
    assert!(copied(&clipboard).is_empty(), "twice");
}

/// The time of the password is over later, and the text of the server stays.
#[gpui_kit::test]
async fn a_copied_password_gives_way(cx: &mut TestAppContext) {
    let clipboard = FakeClipboard::install(cx);
    let fixture = Fixture::new(cx).await;
    let shared = clipboard.clone();
    let attempt = move |text: &str| {
        shared.set(text);
        crate::clipboard::Attempt::Done
    };
    crate::clipboard::tests::TestClipboard::install(attempt, cx);
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.save_password(id, "s3cret", cx);
    fixture.connected(id, cx);
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    fixture.choose("copy-agree", cx);
    fixture.copies(0, "text", cx);
    assert_eq!(clipboard.text().as_deref(), Some("s3cret"));
    fixture.choose(ALLOW, cx);
    assert_eq!(clipboard.text().as_deref(), Some("text"));
    fixture.wait(CLEAR_AFTER * 2, cx);
    assert_eq!(clipboard.text().as_deref(), Some("text"));
}

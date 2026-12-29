//! The answers.

use super::*;

#[gpui_kit::test]
async fn nothing_is_copied_before_the_answer(cx: &mut TestAppContext) {
    for (button, expected, asks_again) in [
        (ALLOW, vec!["second"], false),
        (NOT_NOW, vec![], true),
        (NEVER, vec![], false),
    ] {
        let Stand {
            fixture,
            clipboard,
            id,
            line,
            _server,
            ..
        } = stand(cx).await;
        fixture.copies(0, "first", cx);
        fixture.copies(0, "second", cx);
        let texts = fixture.texts(cx);
        let question = "web-01 wants to copy text to the clipboard.";
        assert!(texts.contains(question), "{texts}");
        assert!(!fixture.has_dialog(cx));
        // The keyboard is still in the terminal, however long that takes.
        crate::double_click::let_time_pass();
        for key in ["enter", "space", "escape", "a"] {
            fixture.press(key, cx);
        }
        assert_eq!(line.take(), "\r \x1ba", "{button}");
        assert!(fixture.wants_to_copy(cx));
        assert!(copied(&clipboard).is_empty(), "{button}");

        fixture.choose(button, cx);
        assert_eq!(copied(&clipboard), expected, "{button}");
        assert!(!fixture.wants_to_copy(cx), "{button}");
        fixture.press("b", cx);
        assert_eq!(line.take(), "b", "{button}");

        fixture.copies(0, "third", cx);
        assert!(!fixture.wants_to_copy(cx), "{button}");
        assert_eq!(copied(&clipboard).len(), expected.len(), "{button}");
        // Another tab of the same login.
        fixture.connected(id, cx);
        fixture.copies(1, "fourth", cx);
        assert_eq!(fixture.wants_to_copy(cx), asks_again, "{button}");
        assert_eq!(copied(&clipboard).len(), expected.len(), "{button}");
        assert_eq!(fixture.notices(cx), 0, "{button}");
    }
}

#[gpui_kit::test]
async fn two_servers_have_their_own_answers(cx: &mut TestAppContext) {
    let Stand {
        fixture,
        clipboard,
        _server,
        ..
    } = stand(cx).await;
    let (_other, port) = silent_server();
    let other = fixture.here(None, "web-02", port, cx);
    fixture.copies(0, "one", cx);
    fixture.connected(other, cx);
    fixture.copies(1, "two", cx);
    assert!(fixture.texts(cx).contains("web-02 wants to copy"));
    fixture.choose(NEVER, cx);
    assert!(copied(&clipboard).is_empty());
    // The first question still waits.
    fixture.click_tab(0, cx);
    assert!(fixture.texts(cx).contains("web-01 wants to copy"));
    fixture.choose(ALLOW, cx);
    assert_eq!(copied(&clipboard), ["one"]);
    fixture.copies(0, "three", cx);
    fixture.click_tab(1, cx);
    fixture.copies(1, "four", cx);
    assert_eq!(copied(&clipboard), ["three"]);
    assert!(!fixture.wants_to_copy(cx));
}

#[gpui_kit::test]
async fn the_menu_takes_an_answer_back(cx: &mut TestAppContext) {
    for (button, state) in [(ALLOW, "Clipboard: allowed"), (NEVER, "Clipboard: never")] {
        let Stand {
            fixture,
            clipboard,
            id,
            _server,
            ..
        } = stand(cx).await;
        // Another tab decides after this one.
        fixture.copies(0, "first", cx);
        fixture.choose(NOT_NOW, cx);
        fixture.connected(id, cx);
        fixture.copies(1, "first", cx);
        fixture.choose(button, cx);
        copied(&clipboard);
        let at = fixture.row_at("web-01", 0.5, cx);
        fixture.click_at(at, gpui_kit::MouseButton::Right, cx);
        let menu = fixture.accessibility_tree(cx);
        assert!(menu.contains(state), "{menu}");
        fixture.choose_item(strings::ASK_AGAIN, cx);
        assert!(fixture.saved_answers(cx).is_empty(), "{button}");
        // Both tabs are still open.
        for index in [1, 0] {
            fixture.click_tab(index, cx);
            fixture.copies(index, "second", cx);
            assert!(fixture.wants_to_copy(cx), "{button}, tab {index}");
        }
        assert!(copied(&clipboard).is_empty(), "{button}");
        // Without an answer there is nothing to take back.
        fixture.click_at(at, gpui_kit::MouseButton::Right, cx);
        assert!(!fixture.accessibility_tree(cx).contains("Clipboard: "));
    }
}

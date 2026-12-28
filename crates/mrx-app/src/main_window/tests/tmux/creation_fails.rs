//! Nothing was created: the window comes back with what was typed and says why.

use gpui_kit::{MouseButton, point};

use super::creating::creating;
use super::ending::said;
use super::*;

impl Fixture {
    /// With a click on the terminal.
    pub fn leave_fields(&self, cx: &mut TestAppContext) {
        self.click_at(point(px(700.), px(400.)), MouseButton::Left, cx);
        self.wait(crate::main_window::questions::QUESTION_TICK, cx);
    }
}

type Say = Box<dyn Fn(&str) -> Answer>;

#[gpui_kit::test]
async fn the_window_comes_back_with_the_reason(cx: &mut TestAppContext) {
    let cases: [(Say, &str); 6] = [
        (
            Box::new(said("~R1\n", "duplicate session: billing\n")),
            "There is already a session with this name.",
        ),
        (
            Box::new(said("~NOFOLDER\n", "")),
            "There is no such folder on the server, or this user may not open it.",
        ),
        (
            Box::new(said("~NOTMUX\n", "")),
            "tmux is not installed on this server.",
        ),
        (
            Box::new(said("~R1\n", "server exited unexpectedly\n")),
            "tmux on the server was just ending, so nothing was created.",
        ),
        (
            Box::new(said("~R1\n", "bad \u{202e}thing\n")),
            "The server refused: bad \u{fffd}thing",
        ),
        (
            Box::new(said("~R1\n", "")),
            "The server refused to create the session.",
        ),
    ];
    for (say, reason) in cases {
        let (fixture, _, _server, wire) = creating(cx).await;
        wire.say(&say, cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(reason), "{reason}\n\n{texts}");
        assert!(!fixture.accessibility_tree(cx).contains('\u{202e}'));
        assert_eq!(fixture.says(0, cx), "Waiting for your answer…");
        assert_eq!(fixture.value_of("session-name", cx), "billing");
        assert_eq!(fixture.value_of("session-folder", cx), "~/billing");
        assert!(fixture.saved_tabs(cx).0.is_empty());
        assert_eq!(wire.polls(), 0, "{reason}");
    }
}

/// The tab was only for this session.
#[gpui_kit::test]
async fn without_another_try_the_tab_goes(cx: &mut TestAppContext) {
    for leave in ["escape", "session-cancel"] {
        let (fixture, _, _server, wire) = creating(cx).await;
        wire.say(&said("~NOFOLDER\n", ""), cx);
        match leave {
            "escape" => fixture.press(leave, cx),
            button => fixture.click(button, cx),
        }
        assert!(!fixture.has_dialog(cx), "{leave}");
        assert_eq!(fixture.tabs(cx), 0, "{leave}");
        assert!(wire.closed.get(), "{leave}");
    }
}

/// It would take the keyboard from another terminal.
#[gpui_kit::test]
async fn the_window_waits_until_its_tab_is_on_the_screen(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = creating(cx).await;
    fixture.shell(id, cx);
    wire.say(&said("~NOFOLDER\n", ""), cx);
    assert!(!fixture.has_dialog(cx));
    fixture.click_tab(0, cx);
    assert!(fixture.has("session-name", cx));
    // What was typed for the terminal must not send it, however long that takes.
    for key in ["l", "s", "enter"] {
        crate::double_click::let_pass(Duration::from_millis(400));
        fixture.press(key, cx);
    }
    assert!(fixture.has("session-name", cx));
    assert_eq!(wire.polls(), 0);
}

/// What was typed for another field must not go into the window.
#[gpui_kit::test]
async fn the_window_waits_until_a_field_is_left(cx: &mut TestAppContext) {
    for field in ["prop-port", "prop-password", "tree-search"] {
        let (fixture, _, _server, wire) = creating(cx).await;
        fixture.make_tall(cx);
        fixture.select("web-01", cx);
        if field == "prop-password" {
            fixture.click("prop-password-saved", cx);
        }
        fixture.replace_text(field, "2", cx);
        wire.say(&said("~NOFOLDER\n", ""), cx);
        fixture.wait(Duration::from_secs(1), cx);
        assert!(!fixture.has_dialog(cx), "{field}");
        assert_eq!(fixture.says(0, cx), "Waiting for your answer…", "{field}");
        fixture.window(cx, |window, cx| window.input("3", cx));
        fixture.leave_fields(cx);
        assert_eq!(fixture.value_of("session-name", cx), "billing", "{field}");
    }
}

/// Then it is not on the screen any more, and nobody can type there.
#[gpui_kit::test]
async fn a_field_that_has_gone_does_not_hold_the_window(cx: &mut TestAppContext) {
    for field in ["prop-password", "prop-port"] {
        let (fixture, _, _server, wire) = creating(cx).await;
        fixture.make_tall(cx);
        fixture.select("web-01", cx);
        match field {
            "prop-port" => fixture.replace_text(field, "", cx),
            _ => {
                fixture.click("prop-password-saved", cx);
                fixture.type_into(field, "s3cret", cx);
            }
        }
        wire.say(&said("~NOFOLDER\n", ""), cx);
        fixture.press("enter", cx);
        fixture.wait(Duration::from_secs(1), cx);
        assert_eq!(fixture.value_of("session-name", cx), "billing", "{field}");
    }
}

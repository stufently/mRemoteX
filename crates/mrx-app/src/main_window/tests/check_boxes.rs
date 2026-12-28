//! The keys of a check box: Space ticks it, and Enter sends the form as it is on the screen.

use gpui_kit::test::TestEventExt as _;
use mrx_core::SecretKind;

use super::asking::{answer_of, connecting, is_waiting, password};
use super::files::folder;
use super::*;
use crate::double_click::let_time_pass;
use crate::settings::Kind;

impl Fixture {
    /// The box has the keyboard and this tick.
    fn is_ticked(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        self.window(cx, |window, _| {
            let found = window.find(id);
            assert_eq!(found.focused(), Some(true), "{id}");
            found.checked().unwrap()
        })
    }

    /// Goes to the box with the keyboard.
    fn go_to_box(&self, id: &'static str, key: &str, ticked: bool, cx: &mut TestAppContext) {
        self.press(key, cx);
        assert!(!self.is_ticked(id, cx), "it is off at first");
        if ticked {
            self.press("space", cx);
        }
        assert_eq!(self.is_ticked(id, cx), ticked);
    }

    /// Enter goes down again and again while somebody holds it.
    pub fn hold_enter(&self, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.key_down("enter", true, cx));
    }
}

#[gpui_kit::test]
async fn enter_on_the_box_sends_the_login(cx: &mut TestAppContext) {
    for ticked in [true, false] {
        let (fixture, id, _server) = connecting(cx).await;
        let mut answer = fixture.login_asks(0, password(false), cx);
        fixture.window(cx, |window, cx| window.input("s3cret", cx));
        fixture.go_to_box("login-save", "tab", ticked, cx);
        // Somebody was still typing something else.
        fixture.press("enter", cx);
        assert!(is_waiting(&mut answer), "too fast");
        assert_eq!(fixture.is_ticked("login-save", cx), ticked);
        let_time_pass();
        fixture.hold_enter(cx);
        assert!(is_waiting(&mut answer), "an Enter from before");
        assert_eq!(fixture.is_ticked("login-save", cx), ticked);
        fixture.press("enter", cx);
        assert_eq!(answer_of(&mut answer), Some(vec!["s3cret".into()]));
        assert!(!fixture.has_dialog(cx));
        fixture.event(0, SessionEvent::Connected, cx);
        let saved = fixture.saved_secret(id, SecretKind::Password, cx);
        assert_eq!(saved.as_deref(), ticked.then_some("s3cret"));
    }
}

/// The two keys can overlap when somebody types fast.
#[gpui_kit::test]
async fn enter_does_not_end_a_space(cx: &mut TestAppContext) {
    let (fixture, _, _server) = connecting(cx).await;
    let mut answer = fixture.login_asks(0, password(false), cx);
    fixture.window(cx, |window, cx| window.input("s3cret", cx));
    fixture.go_to_box("login-save", "tab", false, cx);
    fixture.window(cx, |window, cx| {
        window.key_down("space", false, cx);
        window.key_down("enter", false, cx);
        window.key_up("enter", cx);
    });
    assert!(is_waiting(&mut answer), "too fast");
    assert!(!fixture.is_ticked("login-save", cx));
    fixture.window(cx, |window, cx| window.key_up("space", cx));
    assert!(fixture.is_ticked("login-save", cx));
}

#[gpui_kit::test]
async fn enter_on_cancel_still_cancels(cx: &mut TestAppContext) {
    let (fixture, id, _server) = connecting(cx).await;
    let mut answer = fixture.login_asks(0, password(false), cx);
    fixture.window(cx, |window, cx| window.input("s3cret", cx));
    fixture.go_to_box("login-save", "tab", true, cx);
    fixture.press("tab", cx);
    fixture.press_enter_later(cx);
    assert_eq!(answer_of(&mut answer), None);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
}

#[gpui_kit::test]
async fn enter_on_the_box_connects_quickly(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    for (index, ticked) in [false, true].into_iter().enumerate() {
        fixture.type_into("address", &format!("admin@127.0.0.1:{port}"), cx);
        fixture.click("connect", cx);
        fixture.window(cx, |window, cx| window.input("hunter2", cx));
        fixture.go_to_box("quick-save", "tab", ticked, cx);
        fixture.press_enter_later(cx);
        assert!(!fixture.has_dialog(cx));
        assert_eq!(fixture.tabs(cx), index + 1);
        fixture.event(index, SessionEvent::Connected, cx);
        assert_eq!(fixture.rows(cx).len(), usize::from(ticked));
    }
}

#[gpui_kit::test]
async fn enter_on_i_understand_goes_on_only_with_a_tick(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    fixture.master(Kind::TurnOn, cx);
    // "Cancel" has the keyboard, and the box is before it.
    fixture.go_to_box("understood", "shift-tab", true, cx);
    fixture.press("enter", cx);
    assert!(!fixture.has("master-new", cx), "too fast");
    assert!(fixture.is_ticked("understood", cx));
    fixture.press("space", cx);
    fixture.press_enter_later(cx);
    assert!(!fixture.has("master-new", cx), "nobody has agreed");
    assert!(!fixture.is_ticked("understood", cx));
    fixture.press("space", cx);
    fixture.press("enter", cx);
    assert!(fixture.has("master-new", cx) && !fixture.is_on(cx));
}

/// The settings have nothing to send: every change counts at once.
#[gpui_kit::test]
async fn enter_changes_no_setting(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.click("settings", cx);
    fixture.click("right-click-pastes", cx);
    let pastes =
        |cx: &mut TestAppContext| cx.update(|cx| crate::settings::current(cx).right_click_pastes);
    let before = pastes(cx);
    fixture.press_enter_later(cx);
    assert!(fixture.has_dialog(cx));
    assert_eq!(pastes(cx), before);
    assert_eq!(fixture.is_ticked("right-click-pastes", cx), before);
    fixture.press("space", cx);
    assert_eq!(pastes(cx), !before);
}

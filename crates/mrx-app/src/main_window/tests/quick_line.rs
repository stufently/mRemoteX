//! The line for a quick connection takes no room from the terminals.

use super::line::Line;
use super::shell_fixture::shell;
use super::*;

const OPEN: &str = "ctrl-shift-n";

impl Fixture {
    /// The window without the buttons for testers.
    pub async fn for_user(cx: &mut TestAppContext) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (mut start, end) = fixture::open_folder(dir.path().into());
        start.load_test = false;
        let cmd = vec![shell("cmd", "Command Prompt")];
        start.find_shells = std::rc::Rc::new(move || Box::pin(std::future::ready(cmd.clone())));
        let fixture = Self::open(dir, (start, end), cx).await;
        fixture.wait_for_an_answer(cx);
        fixture
    }

    /// A tab with a server, which gets what is typed.
    pub async fn for_user_with_tab(cx: &mut TestAppContext) -> (Self, Line, TcpListener) {
        let fixture = Self::for_user(cx).await;
        let (server, port) = silent_server();
        let id = fixture.here(None, "web-01", port, cx);
        let line = fixture.open_server(id, cx);
        fixture.event(0, SessionEvent::Connected, cx);
        (fixture, line, server)
    }

    /// How much is above the tabs.
    fn above_tabs(&self, cx: &mut TestAppContext) -> gpui_kit::Pixels {
        self.frame(cx);
        self.main
            .read_with(cx, |main, _| main.tab_scroll.bounds().top())
    }

    fn type_text(&self, text: &str, cx: &mut TestAppContext) {
        self.window(cx, |window, cx| window.input(text, cx));
    }
}

#[gpui_kit::test]
async fn the_line_comes_only_when_it_is_wanted(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    assert!(fixture.has("address", cx), "there is nothing else to do");
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let line = fixture.open_server(id, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    let by_menu: fn(&Fixture, &mut TestAppContext) = |fixture, cx| {
        fixture.click("tree-menu", cx);
        fixture.frame(cx);
        fixture.choose_item("Quick connection", cx);
    };
    let ways: [fn(&Fixture, &mut TestAppContext); 3] = [
        |fixture, cx| fixture.press(OPEN, cx),
        |fixture, cx| fixture.press("ctrl-shift-т", cx),
        by_menu,
    ];
    for open in ways {
        assert!(!fixture.has("address", cx));
        assert_eq!(fixture.above_tabs(cx), px(0.));
        open(&fixture, cx);
        fixture.type_text("web", cx);
        assert_eq!(fixture.value_of("address", cx), "web");
        // Once more: the next letter begins another address.
        fixture.press(OPEN, cx);
        fixture.type_text("db", cx);
        assert_eq!(fixture.value_of("address", cx), "db");
        assert_eq!(line.take(), "");
        fixture.press("escape", cx);
        fixture.press("x", cx);
        assert_eq!(line.take(), "x", "the terminal has the keyboard");
    }
    fixture.press(OPEN, cx);
    assert_eq!(fixture.value_of("address", cx), "", "it was given up");

    // The last tab goes, and the next one begins without the line.
    fixture.update(cx, |main, window, cx| main.close_tab(0, window, cx));
    assert!(fixture.has("address", cx));
    fixture.open_server(id, cx);
    assert!(!fixture.has("address", cx));
}

#[gpui_kit::test]
async fn a_new_connection_closes_the_line(cx: &mut TestAppContext) {
    let (fixture, _line, server) = Fixture::for_user_with_tab(cx).await;
    let port = server.local_addr().unwrap().port();
    fixture.press(OPEN, cx);
    fixture.type_text("web-01:0", cx);
    fixture.press("enter", cx);
    assert!(fixture.texts(cx).contains(strings::BAD_PORT));
    fixture.press("escape", cx);
    assert!(!fixture.texts(cx).contains(strings::BAD_PORT));
    assert_eq!(fixture.above_tabs(cx), px(0.));

    fixture.press(OPEN, cx);
    fixture.type_text(&format!("admin@127.0.0.1:{port}"), cx);
    fixture.press("enter", cx);
    assert!(fixture.has("quick-secret", cx));
    fixture.type_into("quick-secret", "hunter2", cx);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.tabs(cx), 2);
    assert!(!fixture.has("address", cx));
    let line = fixture.attach(1, cx);
    fixture.event(1, SessionEvent::Connected, cx);
    fixture.press("x", cx);
    assert_eq!(line.take(), "x");
}

#[gpui_kit::test]
async fn a_question_keeps_the_line_away(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    let _answer = fixture.ask("SHA256:unknown", cx);
    for key in [OPEN, "ctrl-shift-b"] {
        fixture.press(key, cx);
        assert!(fixture.has_dialog(cx) && !fixture.has("address", cx));
        assert!(fixture.has("tree-menu", cx));
    }
    assert_eq!(line.take(), "");
}

/// Each needs its own place above the tabs.
#[gpui_kit::test]
async fn a_problem_is_shown_without_the_line(cx: &mut TestAppContext) {
    let (fixture, _line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.server(None, "nobody", cx);
    fixture.double_click_row("nobody", cx);
    assert!(fixture.texts(cx).contains(strings::SERVER_HAS_NO_USER));
    assert!(!fixture.has("address", cx));
    assert!(fixture.above_tabs(cx) > px(0.));
}

#[gpui_kit::test]
async fn a_wrong_address_is_named_as_long_as_the_line_is_there(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    let (_server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    let is_named = |cx: &mut TestAppContext| fixture.texts(cx).contains(strings::BAD_PORT);
    for has_tabs in [false, true] {
        if has_tabs {
            fixture.press(OPEN, cx);
        } else {
            fixture.click("address", cx);
        }
        fixture.type_text("web-01:0", cx);
        fixture.press("enter", cx);
        assert!(is_named(cx));
        // Another tab: only the first one takes the line away.
        fixture.double_click_row("web-01", cx);
        assert_eq!(fixture.has("address", cx), has_tabs);
        assert_eq!(is_named(cx), has_tabs);
    }
    fixture.click("address", cx);
    fixture.press("escape", cx);
    assert!(!is_named(cx));
}

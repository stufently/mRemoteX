//! Ctrl+D in a tab whose session is over.

use gpui_kit::{KeyDownEvent, Keystroke, VisualTestContext};

use super::line::Line;
use super::shell_fixture::shell;
use super::*;

const CTRL_D: &str = "\u{4}";

impl Fixture {
    pub fn hold(&self, key: &'static str, cx: &mut TestAppContext) {
        VisualTestContext::from_window(self.window, cx).simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
        self.frame(cx);
    }

    /// A tab of a server with a shell in it.
    fn running(&self, name: &str, port: u16, cx: &mut TestAppContext) -> Line {
        let index = self.tabs(cx);
        let line = self.open_server(self.here(None, name, port, cx), cx);
        self.event(index, SessionEvent::Connected, cx);
        line
    }
}

#[gpui_kit::test]
async fn another_ctrl_d_closes_a_tab_that_is_over(cx: &mut TestAppContext) {
    let closed = || SessionEvent::Closed {
        exit_status: Some(130),
    };
    let lost = || SessionEvent::Failed(SshError::ConnectionLost);
    // The second key is the same one in a Russian layout, as Windows can name it.
    for (key, end) in [("ctrl-d", closed()), ("ctrl-в", lost())] {
        let fixture = Fixture::new(cx).await;
        let (_server, port) = silent_server();
        let line = fixture.running("web-01", port, cx);
        crate::double_click::let_time_pass();
        fixture.press(key, cx);
        assert_eq!(line.take(), CTRL_D, "{key} belongs to a live shell");
        fixture.event(0, end, cx);
        assert!(fixture.last_line(0, cx).contains("Ctrl+D"));

        // It was meant for the shell, and the next one is still held.
        fixture.press(key, cx);
        crate::double_click::let_time_pass();
        fixture.hold(key, cx);
        assert_eq!(fixture.tabs(cx), 1, "{key}");
        fixture.press(key, cx);
        assert_eq!(fixture.tabs(cx), 0, "{key}");
    }
}

#[gpui_kit::test]
async fn ctrl_d_closes_the_tab_of_a_local_shell(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    fixture.replace_shell(cx);
    fixture.update(cx, |main, window, cx| {
        let id = main.tabs.active_tab().unwrap().id;
        let end = mrx_local::LocalEnd::Exited(Some(0));
        main.on_shell_end(id, Some(end), window, cx);
    });
    assert!(fixture.last_line(0, cx).contains("Ctrl+D"));
    crate::double_click::let_time_pass();
    fixture.press("ctrl-d", cx);
    assert_eq!(fixture.tabs(cx), 0);
}

/// It would end the shell there.
#[gpui_kit::test]
async fn a_key_that_is_still_held_does_not_reach_the_next_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let other = fixture.running("web-01", port, cx);
    // It has had the keyboard before.
    fixture.press("ctrl-d", cx);
    assert_eq!(other.take(), CTRL_D);
    fixture.running("web-02", port, cx);
    let closed = SessionEvent::Closed { exit_status: None };
    fixture.event(1, closed, cx);
    crate::double_click::let_time_pass();
    fixture.press("ctrl-d", cx);
    assert_eq!(fixture.tabs(cx), 1);
    fixture.hold("ctrl-d", cx);
    assert_eq!(other.take(), "");
    // A key that was pressed here repeats as usual.
    fixture.press("ctrl-d", cx);
    fixture.hold("ctrl-d", cx);
    assert_eq!(other.take(), CTRL_D.repeat(2));
}

//! What the window and the next session write under the output of the last one.

use mrx_local::LocalEnd;

use super::asking::connecting;
use super::line::Line;
use super::shell_fixture::shell;
use super::*;

const LOCAL_END: &str =
    "The shell has ended (code 0). Press Enter to start it again, Ctrl+D to close the tab.";

/// A window with a local shell or a session in its first tab. Only `show` writes there.
async fn with_tab(is_local: bool, cx: &mut TestAppContext) -> (Fixture, impl Sized + use<>) {
    if is_local {
        let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
        fixture.replace_shell(cx);
        return (fixture, None);
    }
    let (fixture, _, server) = connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    (fixture, Some(server))
}

impl Fixture {
    fn show(&self, text: &str, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| main.tabs.active_tab().unwrap().show(text));
    }

    /// Without the real shell, on an empty screen.
    pub fn replace_shell(&self, cx: &mut TestAppContext) -> Line {
        let session = self.sink(cx);
        let line = self.attach_shell(0, cx);
        let start = Instant::now();
        while session.strong_count() > 1 {
            assert!(start.elapsed() < Duration::from_secs(20), "it still runs");
            std::thread::sleep(Duration::from_millis(10));
        }
        self.show("\x1b[2J\x1b[3J\x1b[H", cx);
        line
    }

    /// The tab holds it, and a shell as long as it can write.
    fn sink(&self, cx: &TestAppContext) -> std::sync::Weak<crate::load_test::Traffic> {
        self.main.read_with(cx, |main, _| {
            Arc::downgrade(&main.tabs.active_tab().unwrap().traffic)
        })
    }

    /// Gives the line that the window writes.
    fn end(&self, is_local: bool, cx: &mut TestAppContext) -> &'static str {
        if !is_local {
            self.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
            return strings::LOST_LINE;
        }
        self.update(cx, |main, window, cx| {
            let id = main.tabs.active_tab().unwrap().id;
            main.on_shell_end(id, Some(LocalEnd::Exited(Some(0))), window, cx);
        });
        LOCAL_END
    }

    fn visible(&self, cx: &TestAppContext) -> Vec<String> {
        self.main
            .read_with(cx, |main, _| main.tabs.active_tab().unwrap().lines())
    }

    /// Lines of the scrollback, and rows on the screen.
    fn size(&self, cx: &TestAppContext) -> (usize, usize) {
        self.main.read_with(cx, |main, _| {
            let (history, size) = main.tabs.active_tab().unwrap().measure();
            (history, size.rows.into())
        })
    }
}

/// The cursor is in the first column, but the line is not free.
#[gpui_kit::test]
async fn the_end_does_not_cover_the_last_line(cx: &mut TestAppContext) {
    for is_local in [true, false] {
        let (fixture, _server) = with_tab(is_local, cx).await;
        fixture.show("first\r\n100 % done\r", cx);
        let line = fixture.end(is_local, cx);
        assert_eq!(fixture.visible(cx), ["first", "100 % done", line]);
    }
}

#[gpui_kit::test]
async fn the_end_needs_no_empty_line(cx: &mut TestAppContext) {
    for is_local in [true, false] {
        let (fixture, _server) = with_tab(is_local, cx).await;
        let (before, rows) = fixture.size(cx);
        fixture.show(&"x\r\n".repeat(rows - 1), cx);
        fixture.end(is_local, cx);
        assert_eq!(fixture.size(cx), (before, rows), "one line too many");
    }
}

#[gpui_kit::test]
async fn a_new_session_is_in_view(cx: &mut TestAppContext) {
    for is_local in [true, false] {
        let (fixture, _server) = with_tab(is_local, cx).await;
        let old: String = (0..200).map(|line| format!("old {line}\r\n")).collect();
        fixture.show(&old, cx);
        let line = fixture.end(is_local, cx);
        fixture.update(cx, |main, _, _| {
            main.tabs.active_tab().unwrap().scroll_up(50)
        });
        assert!(!fixture.visible(cx).iter().any(|other| other == line));
        fixture.press_enter_later(cx);
        assert_ne!(fixture.state(0, cx), "ended");
        // Not by a text: a real shell starts here and can clear the screen at any time.
        let is_in_view = |main: &MainWindow, _: &App| {
            let tab = main.tabs.active_tab().unwrap();
            tab.is_at_the_bottom()
        };
        assert!(fixture.main.read_with(cx, is_in_view), "local: {is_local}");
    }
}

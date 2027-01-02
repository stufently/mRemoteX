//! The end of local shells, with a real one of the computer that runs the tests.

use std::sync::Weak;

use gpui_kit::{KeyDownEvent, Keystroke, VisualTestContext};
use mrx_local::LocalEnd;

use super::listen::listen;
use super::shell_fixture::shell;
use super::*;
use crate::load_test::Traffic;

impl Fixture {
    /// Waits for the prompt: what comes earlier is on the screen twice.
    fn type_line(&self, text: &str, cx: &mut TestAppContext) {
        self.wait_until(cx, |main| {
            let lines = main.tabs.active_tab().unwrap().lines();
            lines.last().is_some_and(|line| line.ends_with(['$', '>']))
        });
        // With the keyboard, as the user does.
        self.window(cx, |window, cx| window.input(text, cx));
        self.press("enter", cx);
    }

    fn send(&self, text: &str, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| main.tabs.active_tab().unwrap().send(text));
    }

    /// Waits until a line of the first tab is this one.
    fn wait_for_line(&self, line: &str, cx: &mut TestAppContext) {
        self.wait_until(cx, |main| {
            let lines = main.tabs.iter().next().unwrap().lines();
            lines.iter().any(|other| other == line)
        });
    }

    fn wait_for_the_end(&self, cx: &mut TestAppContext) {
        self.wait_until(cx, |main| main.tabs.iter().next().unwrap().is_over());
        self.frame(cx);
    }

    /// Only the first tab and its session hold it.
    fn traffic(&self, cx: &TestAppContext) -> Weak<Traffic> {
        self.main.read_with(cx, |main, _| {
            Arc::downgrade(&main.tabs.iter().next().unwrap().traffic)
        })
    }
}

fn wait_until_gone(session: &Weak<Traffic>) {
    let start = Instant::now();
    while session.strong_count() > 0 {
        assert!(start.elapsed() < Duration::from_secs(20), "it still runs");
        std::thread::sleep(Duration::from_millis(10));
    }
}

const ENDED: &str =
    "The shell has ended (code 3). Press Enter to start it again, Ctrl+D to close the tab.";

#[gpui_kit::test]
async fn a_shell_ends_with_its_output_and_starts_again(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    fixture.type_line("echo one", cx);
    fixture.wait_for_line("one", cx);
    // In one line, so that the end follows the output at once.
    let last = if cfg!(windows) {
        "echo two& exit 3"
    } else {
        "echo two; exit 3"
    };
    fixture.type_line(last, cx);
    fixture.wait_for_the_end(cx);
    let lines = fixture
        .main
        .read_with(cx, |main, _| main.tabs.active_tab().unwrap().lines());
    assert_eq!(lines[lines.len() - 2..], ["two", ENDED]);
    assert_eq!(fixture.reasons(cx), ["The shell has ended (code 3)"]);
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::START_SHELL_AGAIN), "{texts}");
    assert!(!texts.contains("onnect again"), "{texts}");

    // This Enter was meant for the shell, and the next one is still held.
    fixture.press("enter", cx);
    crate::double_click::let_time_pass();
    VisualTestContext::from_window(fixture.window, cx).simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(fixture.state(0, cx), "ended");
    fixture.press_enter_later(cx);
    assert_eq!(fixture.state(0, cx), "connected");
    let history = |main: &MainWindow, _: &App| main.tabs.active_tab().unwrap().measure().0;
    assert!(
        fixture.main.read_with(cx, history) > 0,
        "the old output stays"
    );
    fixture.type_line("echo three", cx);
    fixture.wait_for_line("three", cx);
    assert_eq!(fixture.tabs(cx), 1);
}

#[gpui_kit::test]
async fn enter_in_a_live_shell_belongs_to_it(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    let line = fixture.attach_shell(0, cx);
    fixture.press_enter_later(cx);
    assert_eq!(line.take(), "\r");
    // Nor does another way start a second one.
    fixture.update(cx, |main, window, cx| {
        let id = main.tabs.active_tab().unwrap().id;
        main.reconnect(id, window, cx);
    });
    assert!(!line.closed.get());
    fixture.send("echo one\r", cx);
    assert_eq!(line.take(), "echo one\r");
}

#[gpui_kit::test]
async fn a_shell_that_does_not_start_says_why(cx: &mut TestAppContext) {
    let mut missing = shell("cmd", "Command Prompt");
    missing.program.set_file_name("no-such-shell.exe");
    let fixture = Fixture::with_shell(missing, cx).await;
    fixture.wait_for_the_end(cx);
    let reason = fixture.reasons(cx).remove(0);
    assert!(reason.starts_with("The shell did not start: "), "{reason}");
    assert!(reason.len() > "The shell did not start: ".len());
    let text = fixture.main.read_with(cx, |main, _| {
        main.tabs.active_tab().unwrap().lines().join("")
    });
    assert!(
        text.ends_with("Press Enter to try again, Ctrl+D to close the tab."),
        "{text}"
    );
    fixture.press_enter_later(cx);
    fixture.wait_for_the_end(cx);
    assert_eq!(fixture.reasons(cx), [reason]);
}

/// A panic of its thread, or no thread at all.
#[gpui_kit::test]
async fn a_shell_that_goes_without_a_word_ends_the_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    let line = fixture.attach_shell(0, cx);
    let end = |end, cx: &mut TestAppContext| {
        fixture.update(cx, |main, window, cx| {
            let id = main.tabs.active_tab().unwrap().id;
            main.on_shell_end(id, end, window, cx);
        });
    };
    // Its sink is dropped, and with it the sender.
    let (sender, ends) = tokio::sync::mpsc::unbounded_channel();
    fixture.update(cx, |main, window, cx| {
        let tab = main.tabs.iter_mut().next().unwrap();
        let task = listen(ends, tab.id, MainWindow::on_shell_end, window, cx);
        tab.events = Some(task);
    });
    assert_eq!(fixture.state(0, cx), "connected");
    drop(sender);
    cx.run_until_parked();
    assert!(line.closed.get());
    assert_eq!(fixture.reasons(cx), [strings::SHELL_BROKE]);
    // What comes after the end changes nothing.
    end(Some(LocalEnd::Exited(Some(1))), cx);
    assert_eq!(fixture.reasons(cx), [strings::SHELL_BROKE]);
}

#[gpui_kit::test]
async fn closing_a_tab_ends_its_shell(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    fixture.type_line("echo one", cx);
    fixture.wait_for_line("one", cx);
    let session = fixture.traffic(cx);
    assert!(session.strong_count() > 0);
    let start = Instant::now();
    fixture.update(cx, |main, window, cx| main.close_tab(0, window, cx));
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "the window waited"
    );
    wait_until_gone(&session);
}

#[gpui_kit::test]
async fn quitting_ends_the_shells(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    fixture.type_line("echo one", cx);
    fixture.wait_for_line("one", cx);
    let session = fixture.traffic(cx);
    cx.quit();
    wait_until_gone(&session);
}

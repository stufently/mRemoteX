//! Connecting from the tree, and again in the same tab.

use gpui_kit::{KeyDownEvent, Keystroke, VisualTestContext};

use super::line::has_connection;
use super::*;

const LOST: &str = "Connection lost. Press Enter to reconnect, Ctrl+D to close the tab.";

#[gpui_kit::test]
async fn double_click_opens_another_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    for count in 1..=2 {
        fixture.double_click_row("web-01", cx);
        assert_eq!(fixture.tabs(cx), count);
        server.accept().unwrap();
        let line = fixture.last_line(count - 1, cx);
        assert_eq!(line, "", "nothing to press here");
        // The terminal has the keyboard.
        let line = fixture.attach(count - 1, cx);
        fixture.event(count - 1, SessionEvent::Connected, cx);
        fixture.press("x", cx);
        assert_eq!(line.take(), "x");
    }
    fixture.main.read_with(cx, |main, _| {
        assert_eq!(main.tabs.active(), Some(1));
        assert!(main.tabs.iter().all(|tab| tab.title == "web-01"));
        assert!(main.problem.is_none());
    });
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn a_server_without_a_user_says_what_to_do(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let id = fixture.server(None, "web-01", cx);
    fixture.double_click_row("web-01", cx);
    assert_eq!(fixture.tabs(cx), 0);
    assert!(fixture.texts(cx).contains(strings::SERVER_HAS_NO_USER));
    fixture.set(id, cx, |own| {
        (own.user, own.auth) = (Some("admin".into()), Some(mrx_core::AuthKind::KeyFile));
    });
    fixture.double_click_row("web-01", cx);
    assert_eq!(fixture.tabs(cx), 0);
    assert!(fixture.texts(cx).contains(strings::SERVER_HAS_NO_KEY));
}

#[gpui_kit::test]
async fn enter_reconnects_only_a_finished_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    assert!(has_connection(&server));
    let line = fixture.attach(0, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    let show = |text: &str, cx: &mut TestAppContext| {
        fixture.update(cx, |main, _, _| {
            main.tabs.active_tab().unwrap().show(text);
        });
    };
    show(&"old line\r\n".repeat(100), cx);
    let scrollback = |cx: &mut TestAppContext| {
        fixture.update(cx, |main, _, _| main.tabs.active_tab().unwrap().measure().0)
    };
    let before = scrollback(cx);
    assert!(before > 0);

    // Enter in a live tab belongs to the server.
    fixture.press_enter_later(cx);
    assert_eq!(line.take(), "\r");
    assert_eq!(fixture.state(0, cx), "connected");

    // The program there has hidden the cursor, wants the mouse and has colors.
    show("\x1b[?25l\x1b[?1000h\x1b[31mhalf a line", cx);
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    assert!(line.closed.get());
    assert_eq!(fixture.last_line(0, cx), LOST);
    assert!(fixture.texts(cx).contains(strings::CONNECT_AGAIN));
    // This one was meant for the server.
    fixture.press("enter", cx);
    // And these are no wish to connect.
    crate::double_click::let_time_pass();
    for key in ["x", "ctrl-enter", "space"] {
        fixture.press(key, cx);
    }
    VisualTestContext::from_window(fixture.window, cx).simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(fixture.state(0, cx), "ended");
    assert!(!has_connection(&server));
    assert_eq!(line.take(), "");

    fixture.press_enter_later(cx);
    assert_eq!(fixture.state(0, cx), "connecting");
    assert!(has_connection(&server));
    assert!(scrollback(cx) >= before, "the old output stays");
    assert_eq!(fixture.tabs(cx), 1);
    // Not twice either.
    fixture.press_enter_later(cx);
    assert!(!has_connection(&server));
}

#[gpui_kit::test]
async fn key_and_login_errors_do_not_reconnect_by_themselves(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    let errors = [
        SshError::AuthFailed,
        SshError::HostKeyRejected,
        SshError::HostKeyChanged {
            old: "SHA256:old".into(),
            new: "SHA256:new".into(),
        },
        SshError::ConnectionLost,
    ];
    for (index, error) in errors.into_iter().enumerate() {
        fixture.double_click_row("web-01", cx);
        assert!(has_connection(&server));
        fixture.event(index, SessionEvent::Failed(error), cx);
        if fixture.has("key-refuse", cx) {
            fixture.click("key-refuse", cx);
        }
        for _ in 0..60 {
            cx.executor().advance_clock(TICK);
            cx.run_until_parked();
        }
        assert_eq!(fixture.state(index, cx), "ended");
        assert!(!has_connection(&server));
    }
}

#[gpui_kit::test]
async fn login_command_runs_once_after_connect(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let command = "cd /srv\u{3}\nls".to_owned();
    fixture.set(id, cx, |own| own.login_command = Some(command));
    fixture.double_click_row("web-01", cx);
    let line = fixture.attach(0, cx);
    fixture.update(cx, |main, _, _| main.tabs.active_tab().unwrap().send("ls"));
    assert_eq!(line.take(), "", "there is no shell yet");
    fixture.event(0, SessionEvent::Connected, cx);
    // As typed text, without the Ctrl+C of a foreign file.
    assert_eq!(line.take(), "cd /srv\rls\r");
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(line.take(), "");

    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    let line = fixture.attach(0, cx);
    assert_eq!(line.take(), "");
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(line.take(), "cd /srv\rls\r", "once for each connection");
}

#[gpui_kit::test]
async fn deleted_server_keeps_its_open_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    assert!(has_connection(&server));
    let line = fixture.attach(0, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.run(mrx_core::Command::Remove { id }, cx);
    assert_eq!(fixture.state(0, cx), "connected");
    fixture.press("x", cx);
    assert_eq!(line.take(), "x");

    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.reasons(cx), [strings::SERVER_IS_GONE]);
    assert_eq!(fixture.tabs(cx), 1);
    assert!(!has_connection(&server));
}

/// The next connection takes what the document says then.
#[gpui_kit::test]
async fn a_reconnect_goes_to_the_address_of_now(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (old, port) = silent_server();
    let (new, new_port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    assert!(has_connection(&old));
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.set(id, cx, |own| own.port = Some(new_port));
    fixture.choose("connect-tab", cx);
    assert!(has_connection(&new) && !has_connection(&old));
    let host = |main: &MainWindow, _: &App| main.tabs.active_tab().unwrap().origin.host.clone();
    let host = fixture.main.read_with(cx, host);
    assert_eq!(host, Some(HostId::new("127.0.0.1", new_port)));
}

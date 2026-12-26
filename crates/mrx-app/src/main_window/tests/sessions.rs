//! The end of sessions.

use super::*;

#[gpui_kit::test]
async fn a_failure_is_readable_in_the_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    drop(server);
    fixture.quick("connect-many", port, cx);
    fixture.wait_until(cx, |main| main.tabs.iter().all(SessionTab::is_over));
    let reasons = fixture.reasons(cx);
    assert_eq!(reasons.len(), 10);
    for reason in reasons {
        assert!(reason.starts_with("Not connected: "), "{reason}");
        assert!(!reason.contains("hunter2"));
    }
}

#[gpui_kit::test]
async fn quitting_ends_the_sessions(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.quick("connect", port, cx);
    let (connection, _) = server.accept().unwrap();
    cx.quit();
    wait_for_end(connection);
}

#[gpui_kit::test]
async fn closing_a_tab_that_connects_again_ends_the_new_session(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.here(None, "web-01", port, cx);
    fixture.double_click_row("web-01", cx);
    let (first, _) = server.accept().unwrap();
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    wait_for_end(first);
    fixture.press_enter_later(cx);
    let (second, _) = server.accept().unwrap();
    fixture.update(cx, |main, window, cx| main.close_tab(0, window, cx));
    wait_for_end(second);
}

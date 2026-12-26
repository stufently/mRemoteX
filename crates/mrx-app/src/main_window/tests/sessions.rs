//! Connecting and the end of sessions.

use gpui_kit::component::input::Undo;

use super::*;

#[gpui_kit::test]
async fn the_secret_is_forgotten_after_connecting(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let secret = |cx: &mut TestAppContext| {
        let form = fixture.main.read_with(cx, |main, _| main.form.clone());
        form.read_with(cx, |form, cx| form.secret_len(cx))
    };
    fixture.type_into("secret", "hunter2", cx);
    fixture.click("connect", cx);
    let problem = fixture.main.read_with(cx, |main, _| main.problem.clone());
    assert_eq!(problem.unwrap(), "Enter the host.");
    assert_eq!(secret(cx), 7, "the user may correct the form");

    fixture.type_into("host", "127.0.0.1", cx);
    fixture.type_into("port", &port.to_string(), cx);
    fixture.type_into("user", "admin", cx);
    fixture.press("enter", cx);
    fixture.main.read_with(cx, |main, _| {
        assert_eq!(main.tabs.len(), 1);
        assert!(main.problem.is_none());
    });
    assert_eq!(secret(cx), 0);
    fixture.click("secret", cx);
    fixture.window(cx, |window, cx| window.dispatch_action(Box::new(Undo), cx));
    assert_eq!(secret(cx), 0);

    fixture.type_into("secret", "hunter2", cx);
    assert_eq!(secret(cx), 7);
    fixture.click("connect-many", cx);
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 11);
    assert_eq!(secret(cx), 0);
}

#[gpui_kit::test]
async fn a_failure_is_readable_in_the_tab(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    drop(server);
    fixture.fill_form(port, cx);
    fixture.click("connect-many", cx);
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
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    let (connection, _) = server.accept().unwrap();
    cx.quit();
    wait_for_end(connection);
}

//! A tab that cannot connect, again and again.

use super::*;

#[gpui_kit::test]
async fn the_same_failure_has_one_line(cx: &mut TestAppContext) {
    let (fixture, _, _server) = super::asking::connecting(cx).await;
    let fail = |cx: &mut TestAppContext| {
        fixture.event(0, SessionEvent::Failed(SshError::AuthFailed), cx);
    };
    let lines = |cx: &mut TestAppContext| {
        fixture
            .main
            .read_with(cx, |main, _| main.tabs.active_tab().unwrap().lines())
    };
    fail(cx);
    for _ in 0..3 {
        fixture.press_enter_later(cx);
        assert_eq!(fixture.state(0, cx), "connecting");
        fail(cx);
        assert_eq!(lines(cx), [strings::FAILED_LINE]);
    }
    // A server that lets in and closes at once says something each time.
    fixture.press_enter_later(cx);
    fixture.update(cx, |main, _, _| {
        main.tabs.active_tab().unwrap().show("welcome\r\n");
    });
    fail(cx);
    let all = [strings::FAILED_LINE, "welcome", strings::FAILED_LINE];
    assert_eq!(lines(cx), all);
}

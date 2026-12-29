//! What a screen reader finds over the terminal.

use super::again::SECOND;
use super::*;

#[gpui_kit::test]
async fn the_state_of_a_session_can_be_read(cx: &mut TestAppContext) {
    let (fixture, _, server, wire) = shown(cx).await;
    let reads = |expected: &str, cx: &mut TestAppContext| {
        let read = fixture.read_aloud(cx);
        // The value of one element, and nothing else in it.
        let line = format!("\"{expected}\"");
        assert!(
            read.lines().any(|text| text.starts_with(&line)),
            "{line}\n\n{read}"
        );
    };
    reads("Connected", cx);
    reads(
        &format!("127.0.0.1:{}", server.local_addr().unwrap().port()),
        cx,
    );
    let exit_status = Some(0);
    fixture.event(0, SessionEvent::Exited { exit_status }, cx);
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    reads(strings::DETACHED, cx);
    fixture.press_enter_later(cx);
    reads("Connecting…", cx);
    for seconds in [1, 2] {
        fixture.lose(0, cx);
        reads(
            &format!("Trying again in {seconds} s. Connection lost."),
            cx,
        );
        fixture.wait(SECOND * seconds, cx);
    }
}

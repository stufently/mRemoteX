//! What the tries of a lost tab leave alone.

use std::cell::Cell;

use super::again::SECOND;
use super::*;
use crate::session_tab::SessionTab;

/// Another tab is in use meanwhile.
#[gpui_kit::test]
async fn a_countdown_disturbs_nobody(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let shell = fixture.shell(id, cx);
    fixture.open_session(id, billing(port), cx);
    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    for pause in [1, 2, 5, 10, 30] {
        fixture.lose(1, cx);
        fixture.wait(SECOND * pause, cx);
        assert_eq!(fixture.state(1, cx), "connecting");
    }
    while let Some(job) = jobs.next() {
        job.send(Ok(())).unwrap();
        fixture.wait(SECOND, cx);
    }
    fixture.lose(1, cx);
    let drawn = Rc::new(Cell::new(0));
    let count = drawn.clone();
    let _watch = cx.update(|cx| cx.observe(&fixture.main, move |_, _| count.set(count.get() + 1)));
    for second in 0..30 {
        assert_eq!(fixture.state(1, cx), "ended");
        assert!(drawn.get() >= second, "the window shows an old number");
        fixture.wait(SECOND, cx);
    }
    assert_eq!(fixture.state(1, cx), "connecting");
    assert!(jobs.next().is_none(), "nothing to save");
    assert_eq!(fixture.active(cx), Some(0));
    assert!(!fixture.has_dialog(cx));
    fixture.press("x", cx);
    assert_eq!(shell.sent(), "x", "the keyboard stays where it is");
}

/// A server that is away all night must not push the work of the evening out.
#[gpui_kit::test]
async fn tries_leave_the_old_output_alone(cx: &mut TestAppContext) {
    let (fixture, _, _server, _) = shown(cx).await;
    let tab = |cx: &TestAppContext, look: &dyn Fn(&SessionTab) -> usize| {
        let main = &fixture.main;
        main.read_with(cx, |main, _| look(main.tabs.active_tab().unwrap()))
    };
    let lines = "line\r\n".repeat(100);
    fixture.update(cx, |main, _, _| {
        main.tabs.active_tab().unwrap().show(&lines)
    });
    fixture.lose(0, cx);
    fixture.wait(SECOND, cx);
    let kept = tab(cx, &|tab| tab.measure().0);
    assert!(kept >= 100, "{kept}");
    fixture.update(cx, |main, _, _| {
        main.tabs.active_tab().unwrap().scroll_up(50)
    });
    for pause in [2, 5, 10, 30] {
        fixture.lose(0, cx);
        assert!(fixture.says(0, cx).contains("Trying again"));
        fixture.wait(SECOND * pause, cx);
        assert_eq!(fixture.state(0, cx), "connecting");
    }
    assert_eq!(tab(cx, &|tab| tab.measure().0), kept);
    assert_eq!(tab(cx, &|tab| tab.is_at_the_bottom().into()), 0);
}

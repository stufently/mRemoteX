//! When `session.json` is written.

use mrx_core::{Command, SavedTab, SessionState};

use super::restoring::{address, saved};
use super::*;

#[gpui_kit::test]
async fn the_session_is_saved_a_second_after_a_change(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    let id = fixture.here(Some(folder), "web-01", port, cx);
    let file = fixture.dir.path().join("session.json");
    fixture.double_click_row("EU", cx);
    fixture.double_click_row("web-01", cx);
    cx.executor().advance_clock(Duration::from_millis(900));
    cx.run_until_parked();
    fixture.wait_until_saved(cx);
    assert!(!file.exists());
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    let start = Instant::now();
    while !file.exists() {
        assert!(start.elapsed() < Duration::from_secs(10), "not saved");
        std::thread::sleep(Duration::from_millis(5));
    }
    let expected = SessionState {
        tabs: vec![SavedTab::Server(id)],
        active: Some(0),
        expanded: vec![folder],
    };
    assert_eq!(saved(fixture.dir.path()), expected);
    // At the end without the second, and without folders that are gone.
    fixture.update(cx, |main, window, cx| main.close_tab(0, window, cx));
    fixture.run(Command::Remove { id: folder }, cx);
    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);
    assert_eq!(saved(dir.path()), SessionState::default());
}

/// Nobody loses data without the tabs, so nobody hears of it.
#[gpui_kit::test]
async fn a_session_that_cannot_be_saved_stops_nothing(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(tempfile::tempdir().unwrap(), cx).await;
    let workspace = fixture.workspace(cx).unwrap();
    let is_quiet = |cx: &mut TestAppContext| {
        workspace.read_with(cx, |workspace, _| {
            workspace.is_saved() && !workspace.has_failed && workspace.troubles().next().is_none()
        })
    };
    let tabs = vec![address("127.0.0.1", 22)];
    workspace.update(cx, |workspace, cx| {
        workspace.set_tabs(tabs.clone(), Some(0), cx);
        workspace.save_session(cx);
    });
    let (sent, answer) = jobs.session().unwrap();
    assert_eq!(sent.tabs, tabs);
    assert!(is_quiet(cx), "nobody waits for it");
    answer.send(false).unwrap();
    cx.run_until_parked();
    assert!(is_quiet(cx));
    // The end tries it once more, and the window goes at once.
    assert!(fixture.close(cx));
    let (sent, _answer) = jobs.session().unwrap();
    assert_eq!(sent.tabs, tabs);
}

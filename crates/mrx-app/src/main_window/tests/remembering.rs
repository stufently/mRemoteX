//! When `session.json` is written.

use mrx_core::{Agent, Before, Command, SavedTab, SessionState};

use super::restoring::{address, saved};
use super::*;
use crate::saver::NotSaved;
use crate::workspace::Workspace;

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
        ..SessionState::default()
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

#[gpui_kit::test]
async fn folders_and_commands_of_sessions_are_saved(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let [kept, deleted] = ["web-01", "web-02"].map(|name| fixture.here(None, name, port, cx));
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| {
        for path in ["~/billing", "/srv"] {
            workspace.remember_folder(kept, path.into(), cx);
        }
        workspace.remember_folder(deleted, "~/old".into(), cx);
        for server in [kept, deleted] {
            workspace.set_pinned(server, "billing".into(), true, cx);
        }
        workspace.set_launch(Agent::Claude, Some("claude --continue".into()), cx);
        workspace.set_launch(Agent::Codex, Some("codex -a".into()), cx);
        workspace.set_launch(Agent::Codex, None, cx);
    });
    fixture.run(Command::Remove { id: deleted }, cx);
    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);
    let session = saved(dir.path());
    let folders = ["/srv", "~/billing"].map(String::from).into();
    assert!(session.folders == [(kept, folders)].into());
    assert!(session.pinned == [(kept, vec!["billing".to_owned()])].into());
    let launch = (Agent::Claude, "claude --continue".to_owned());
    assert!(session.launch == [launch].into());
}

/// Folders of deleted servers leave the disk, but not before the servers have.
#[gpui_kit::test]
async fn folders_go_after_their_server(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(tempfile::tempdir().unwrap(), cx).await;
    let failed = || Err(NotSaved::Failed("the disk is full".into()));
    let workspace = fixture.workspace(cx).unwrap();
    let parent = fixture.folder(None, "EU", cx);
    let id = fixture.server(Some(parent), "web-01", cx);
    for _ in 0..2 {
        jobs.next().unwrap().send(Ok(())).unwrap();
    }
    workspace.update(cx, |workspace, cx| {
        workspace.remember_folder(id, "~/billing".into(), cx);
    });
    let sent = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(1100));
        cx.run_until_parked();
        let (session, answer) = jobs.session()?;
        answer.send(true).unwrap();
        cx.run_until_parked();
        Some(session.folders)
    };
    let folders = Some([(id, vec!["~/billing".to_owned()])].into());
    assert!(sent(cx) == folders);

    // Not saved, and the servers come back.
    let before = fixture.document(cx, Before::of);
    fixture.run(Command::Remove { id: parent }, cx);
    let after = fixture.document(cx, |document| document.tree.clone());
    jobs.next().unwrap().send(failed()).unwrap();
    assert!(sent(cx).is_none());
    assert!(workspace.update(cx, |workspace, cx| workspace.take_back(before, &after, cx)));
    jobs.next().unwrap().send(Ok(())).unwrap();
    assert!(sent(cx).is_none());
    let kept = fixture.document(cx, |document| document.session.folders.clone());
    assert!(Some(kept) == folders);

    // Not saved at first, but then.
    fixture.run(Command::Remove { id: parent }, cx);
    jobs.next().unwrap().send(failed()).unwrap();
    assert!(sent(cx).is_none());
    workspace.update(cx, Workspace::save);
    jobs.next().unwrap().send(Ok(())).unwrap();
    assert!(sent(cx) == Some([].into()));
}

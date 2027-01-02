//! `session.json`: the tabs and the open folders of the last time.

use std::path::Path;

use mrx_core::{Command, Document, LoginChange, NodeId, SavedTab, SessionState};
use mrx_store::Part;
use tempfile::TempDir;

use super::files::{ready, save_tree};
use super::line::has_connection;
use super::*;

pub fn address(host: &str, port: u16) -> SavedTab {
    SavedTab::Address {
        host: host.into(),
        port,
        user: "admin".into(),
    }
}

/// Two servers on this computer in a folder, and what `session` makes of them.
pub fn folder_with(port: u16, session: impl FnOnce(&[NodeId; 3]) -> SessionState) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, mut document) = ready(dir.path());
    let mut run = |command| document.apply(command, LoginChange::Allow).unwrap();
    let name = "EU".to_owned();
    let folder = run(Command::AddFolder { parent: None, name }).unwrap();
    let props = mrx_core::Props {
        port: Some(port),
        user: Some("admin".into()),
        ..Default::default()
    };
    run(Command::SetProps { id: folder, props });
    let [first, second] = ["web-01", "web-02"].map(|name| {
        let command = Command::AddServer {
            parent: Some(folder),
            name: name.into(),
            host: "127.0.0.1".into(),
        };
        run(command).unwrap()
    });
    save_tree(&mut store, &document);
    let session = session(&[folder, first, second]);
    store.save(Part::Session(session)).unwrap();
    dir
}

pub fn saved(dir: &Path) -> SessionState {
    let json = std::fs::read(dir.join("session.json")).unwrap();
    mrx_store::session_from_json(&json).unwrap()
}

impl Fixture {
    pub fn titles(&self, cx: &TestAppContext) -> Vec<String> {
        self.main.read_with(cx, |main, _| {
            main.tabs.iter().map(|tab| tab.title.to_string()).collect()
        })
    }

    pub fn active(&self, cx: &TestAppContext) -> Option<usize> {
        self.main.read_with(cx, |main, _| main.tabs.active())
    }

    /// The window goes, and the thread of the saver after it.
    pub fn quit(self, cx: &mut TestAppContext) -> TempDir {
        assert!(self.close(cx));
        self.window(cx, |window, _| window.remove_window());
        self.end.finish_all(Duration::from_secs(20));
        self.dir
    }
}

#[gpui_kit::test]
async fn restored_ssh_tabs_wait_for_a_click(cx: &mut TestAppContext) {
    let (server, port) = silent_server();
    let dir = folder_with(port, |[_, first, second]| SessionState {
        tabs: vec![
            SavedTab::Server(*first),
            address("127.0.0.1", port),
            SavedTab::Server(*second),
        ],
        active: Some(2),
        ..SessionState::default()
    });
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.titles(cx), ["web-01", "127.0.0.1", "web-02"]);
    assert_eq!(fixture.active(cx), Some(2));
    // Looking at them connects nothing, nor does waiting.
    for _ in 0..3 {
        fixture.press("ctrl-tab", cx);
        cx.executor().advance_clock(TICK * 5);
        cx.run_until_parked();
    }
    assert!(!fixture.has_dialog(cx));
    assert!(!has_connection(&server));
    for index in 0..3 {
        assert_eq!(fixture.state(index, cx), "waiting");
        assert_eq!(fixture.last_line(index, cx), strings::WAITING_LINE);
    }

    // Enter in the tab, then a click on another one.
    fixture.press_enter_later(cx);
    assert!(has_connection(&server));
    fixture.click_tab(0, cx);
    assert!(has_connection(&server));
    let states = [0, 1, 2].map(|index| fixture.state(index, cx));
    assert_eq!(states, ["connecting", "waiting", "connecting"]);
    // Another click on a tab that connects already.
    fixture.click_tab(0, cx);
    assert!(!has_connection(&server));
    // A quick connection has to ask.
    fixture.click_tab(1, cx);
    assert_eq!(fixture.value_of("quick-user", cx), "admin");
    assert!(!has_connection(&server));
}

#[gpui_kit::test]
async fn tab_of_a_deleted_server_is_not_restored(cx: &mut TestAppContext) {
    let (_server, port) = silent_server();
    let dir = folder_with(port, |[folder, first, second]| SessionState {
        tabs: [first, second].map(|id| SavedTab::Server(*id)).into(),
        active: Some(1),
        expanded: vec![*folder],
        ..SessionState::default()
    });
    let (mut store, mut document) = ready(dir.path());
    let id = document.tree.find("web-02")[0];
    let removed = document.apply(Command::Remove { id }, LoginChange::Allow);
    removed.unwrap();
    save_tree(&mut store, &document);
    drop(store);
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.titles(cx), ["web-01"]);
    assert_eq!(fixture.active(cx), Some(0));
    assert_eq!(
        fixture.rows(cx),
        ["EU", "web-01"],
        "the folder is open again"
    );
}

/// Between the others, as it was left.
#[gpui_kit::test]
async fn a_local_tab_keeps_its_place(cx: &mut TestAppContext) {
    let (_server, port) = silent_server();
    let local = SavedTab::Local("powershell".into());
    let tabs = |first: NodeId, second: NodeId| {
        let [first, second] = [first, second].map(SavedTab::Server);
        vec![first, local.clone(), second]
    };
    let mut ids = None;
    let dir = folder_with(port, |[_, first, second]| {
        ids = Some((*first, *second));
        SessionState {
            tabs: tabs(*first, *second),
            active: Some(1),
            ..SessionState::default()
        }
    });
    let (first, second) = ids.unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.titles(cx), ["web-01", "powershell", "web-02"]);
    assert_eq!(fixture.active(cx), Some(1));
    fixture.press("ctrl-tab", cx);
    let dir = fixture.quit(cx);
    let session = saved(dir.path());
    assert_eq!(session.tabs, tabs(first, second));
    assert_eq!(session.active, Some(2));
}

#[gpui_kit::test]
async fn a_tab_can_be_moved_with_the_mouse(cx: &mut TestAppContext) {
    let (_server, port) = silent_server();
    let dir = folder_with(port, |[_, first, second]| SessionState {
        tabs: [first, second].map(|id| SavedTab::Server(*id)).into(),
        active: Some(0),
        ..SessionState::default()
    });
    let fixture = Fixture::with_folder(dir, cx).await;
    let from = fixture.tab_at(0, 0.5, cx);
    let to = fixture.tab_at(1, 0.8, cx);
    fixture.window(cx, |window, cx| window.drag(from, to, cx));
    fixture.frame(cx);
    assert_eq!(fixture.titles(cx), ["web-02", "web-01"]);
    assert_eq!(fixture.active(cx), Some(1), "the same tab");
    assert_eq!(fixture.state(1, cx), "waiting", "that was no click");
    let dir = fixture.quit(cx);
    let (_, document): (_, Document) = ready(dir.path());
    let names = document.session.tabs.iter().map(|tab| match tab {
        SavedTab::Server(id) => document.tree.get(*id).unwrap().name.clone(),
        _ => panic!("another tab"),
    });
    assert_eq!(names.collect::<Vec<_>>(), ["web-02", "web-01"]);
}

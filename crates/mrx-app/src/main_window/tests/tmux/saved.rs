//! The tabs of the last time.

use mrx_core::{Command, LoginChange, SavedTab, SessionState};

use super::super::files::{ready, save_tree};
use super::super::line::has_connection;
use super::super::restoring::{folder_with, saved};
use super::*;

#[gpui_kit::test]
async fn a_tab_comes_back_in_its_place_until_it_is_closed(cx: &mut TestAppContext) {
    let (server, port) = silent_server();
    let mut tabs = Vec::new();
    let dir = folder_with(port, |[_, first, second]| {
        let tmux = SavedTab::Tmux {
            server: *first,
            session: billing(port),
        };
        tabs = vec![SavedTab::Server(*first), tmux, SavedTab::Server(*second)];
        SessionState {
            tabs: tabs.clone(),
            active: Some(1),
            ..SessionState::default()
        }
    });
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.titles(cx), ["web-01", "billing", "web-02"]);
    assert_eq!(fixture.active(cx), Some(1));
    for _ in 0..60 {
        cx.executor().advance_clock(TICK);
        cx.run_until_parked();
    }
    assert_eq!(fixture.state(1, cx), "waiting");
    assert_eq!(fixture.last_line(1, cx), strings::WAITING_LINE);
    assert!(!has_connection(&server));
    fixture.press_enter_later(cx);
    assert!(has_connection(&server));
    assert_eq!(fixture.state(1, cx), "connecting");
    let dir = fixture.quit(cx);
    assert!(saved(dir.path()).tabs == tabs);

    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.update(cx, |main, window, cx| main.close_tab(1, window, cx));
    let dir = fixture.quit(cx);
    tabs.remove(1);
    assert!(saved(dir.path()).tabs == tabs);
}

#[gpui_kit::test]
async fn a_tab_goes_with_its_server(cx: &mut TestAppContext) {
    let (_server, port) = silent_server();
    let dir = folder_with(port, |[_, first, second]| {
        let tab = |server: &NodeId| SavedTab::Tmux {
            server: *server,
            session: billing(port),
        };
        SessionState {
            tabs: vec![tab(first), tab(second)],
            active: Some(1),
            ..SessionState::default()
        }
    });
    let (mut store, mut document) = ready(dir.path());
    let id = document.tree.find("web-02")[0];
    let removed = document.apply(Command::Remove { id }, LoginChange::Allow);
    removed.unwrap();
    save_tree(&mut store, &document);
    drop(store);
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.titles(cx), ["billing"]);
    let dir = fixture.quit(cx);
    assert_eq!(saved(dir.path()).tabs.len(), 1);
}

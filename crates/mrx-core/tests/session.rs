//! The limits of what the window remembers.

mod common;

use common::server;
use mrx_core::{
    Account, Agent, Document, NodeId, SavedSession, SavedTab, SeenEnd, SessionState, normal_host,
};

const STAMP: &str = "1798300100000000000";

fn account(host: &str) -> Account {
    Account {
        host: host.to_owned(),
        port: 22,
        user: "root".to_owned(),
    }
}

fn tmux(document: &mut Document, name: &str) -> SavedTab {
    SavedTab::Tmux {
        server: server(document, None, "web"),
        session: SavedSession {
            pid: 812,
            start: 1_798_300_000,
            id: 3,
            created: 1_798_300_100,
            name: name.to_owned(),
            host: "192.0.2.10".to_owned(),
            port: 22,
            user: "root".to_owned(),
        },
    }
}

fn seen(server: NodeId, pane: u32, stamp: &str) -> SeenEnd {
    SeenEnd {
        server,
        pid: 812,
        start: 1_798_300_000,
        pane,
        stamp: stamp.to_owned(),
    }
}

#[test]
fn the_newest_folder_is_the_first_and_an_eleventh_goes() {
    let mut document = Document::default();
    let id = server(&mut document, None, "web");
    let mut state = SessionState::default();
    for number in 0..11 {
        state.remember_folder(id, format!("~/{number}"));
    }
    let expected: Vec<_> = (1..11).rev().map(|number| format!("~/{number}")).collect();
    assert_eq!(state.folders[&id], expected);
    // Used again: no second time in the list, and nothing else goes.
    state.remember_folder(id, "~/1".to_owned());
    assert_eq!(state.folders[&id][..2], ["~/1", "~/10"]);
    assert_eq!(state.folders[&id].len(), 10);
    // The home folder is always there, and a cut path would be another folder.
    let before = state.clone();
    for bad in [String::new(), "x".repeat(4097)] {
        state.remember_folder(id, bad);
    }
    assert!(state == before);
}

#[test]
fn only_a_changed_command_is_kept() {
    let mut state = SessionState::default();
    let set = |state: &mut SessionState, text: &str| {
        state.set_launch(Agent::Claude, Some(text.to_owned()));
    };
    set(&mut state, "claude --continue");
    assert_eq!(state.launch_command(Agent::Claude), "claude --continue");
    assert_eq!(state.launch_command(Agent::Antigravity), "agy");
    assert_eq!(state.launch_command(Agent::OpenCode), "opencode");
    // A command that cannot be used does not take the place of a good one.
    for bad in ["", "a\nb", "a\u{2028}b", &"x".repeat(4097)] {
        set(&mut state, bad);
        assert_eq!(state.launch_command(Agent::Claude), "claude --continue");
    }
    set(&mut state, "claude");
    assert!(state.launch.is_empty());
    set(&mut state, &"x".repeat(4096));
    state.set_launch(Agent::Claude, None);
    assert!(state.launch.is_empty());
}

#[test]
fn an_answer_counts_for_every_spelling_of_the_address() {
    let mut state = SessionState::default();
    state.set_clipboard(account("Web-01"), Some(true));
    assert_eq!(state.clipboard_answer(&account("web-01")), Some(true));
    state.set_clipboard(account("WEB-01"), Some(false));
    assert_eq!(state.clipboard_answer(&account("web-01")), Some(false));
    assert_eq!(state.clipboard.len(), 1);
    assert!(account("[2001:DB8:0:0:0:0:0:1]") == account("2001:db8::1"));
    let others = [
        account("web-02"),
        Account {
            port: 2222,
            ..account("web-01")
        },
        Account {
            user: "Root".to_owned(),
            ..account("web-01")
        },
    ];
    for other in others {
        assert_eq!(state.clipboard_answer(&other), None);
    }
    state.set_clipboard(account("web-01"), None);
    assert!(state.clipboard.is_empty());
    assert_eq!(normal_host("[::1]"), "::1");
}

#[test]
fn the_oldest_answer_goes() {
    let mut state = SessionState::default();
    for number in 0..1001 {
        state.set_clipboard(account(&format!("web-{number}")), Some(true));
    }
    assert_eq!(state.clipboard.len(), 1000);
    assert_eq!(state.clipboard_answer(&account("web-0")), None);
    assert_eq!(state.clipboard_answer(&account("web-1")), Some(true));
    assert_eq!(state.clipboard_answer(&account("web-1000")), Some(true));
}

#[test]
fn what_is_too_long_never_stays() {
    let mut document = Document::default();
    let id = server(&mut document, None, "web");
    let answers = (0..1002).map(|number| (account(&format!("web-{number}")), true));
    let mut paths: Vec<_> = (0..11).map(|number| format!("~/{number}")).collect();
    paths.insert(1, "x".repeat(4097));
    let mut pins: Vec<_> = (0..101).map(|number| format!("ж{number}")).collect();
    pins.extend([String::new(), "ж".repeat(257), "ж1".to_owned()]);
    let mut state = SessionState {
        tabs: vec![tmux(&mut document, &"ж".repeat(300)), SavedTab::Server(id)],
        folders: [(id, paths)].into(),
        launch: [
            (Agent::Codex, "x".repeat(4097)),
            (Agent::Qwen, "qwen".to_owned()),
            (Agent::Claude, "claude -c".to_owned()),
        ]
        .into(),
        clipboard: answers.collect(),
        seen: (0..1001).map(|pane| seen(id, pane, STAMP)).collect(),
        pinned: [(id, pins)].into(),
        ..SessionState::default()
    };
    state.tidy();
    let SavedTab::Tmux { session, .. } = &state.tabs[0] else {
        panic!("another tab");
    };
    // Cut, because it is only shown. A cut path or command would mean something else.
    assert_eq!(session.name, "ж".repeat(256));
    let expected: Vec<_> = (0..10).map(|number| format!("~/{number}")).collect();
    assert_eq!(state.folders[&id], expected);
    assert_eq!(state.launch.len(), 1);
    assert_eq!(state.launch[&Agent::Claude], "claude -c");
    assert_eq!(state.clipboard.len(), 1000);
    assert!(state.clipboard[0].0 == account("web-2"));
    assert_eq!((state.seen.len(), state.seen[0].pane), (1000, 1));
    // A cut name would be another session.
    let expected: Vec<_> = (1..101).map(|number| format!("ж{number}")).collect();
    assert_eq!(state.pinned[&id], expected);
    let once = state.clone();
    state.tidy();
    assert!(state == once);
}

#[test]
fn a_pane_has_one_seen_end_and_a_strange_one_goes() {
    let mut document = Document::default();
    let id = server(&mut document, None, "web");
    let later = "1798300200000000000";
    let bad = ["", "hunter2", "179830010000000000", "179830010000000000x"];
    let mut state = SessionState {
        seen: vec![seen(id, 4, STAMP), seen(id, 5, STAMP), seen(id, 4, later)],
        ..SessionState::default()
    };
    state.seen.extend(bad.map(|bad| seen(id, 6, bad)));
    state.tidy();
    assert!(state.seen == [seen(id, 5, STAMP), seen(id, 4, later)]);
}

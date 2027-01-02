//! Names, addresses and users of a file never get into a `Debug` text.

mod common;

use common::server;
use mrx_core::{
    Account, Agent, Document, HostRecord, NodeKind, Protocol, SavedSession, SavedTab, SeenEnd,
    SessionState, parse_address,
};

#[test]
fn debug_texts_name_only_the_kind() {
    let secret = "secret.example";
    let text = || secret.to_owned();
    let mut document = Document::default();
    let id = server(&mut document, None, "web");
    let server = NodeKind::Server {
        protocol: Protocol::Ssh,
        host: text(),
    };
    let foreign = NodeKind::Foreign {
        protocol: text(),
        host: text(),
    };
    let record = HostRecord {
        host: text(),
        port: 22,
        key: text(),
    };
    let tab = SavedTab::Address {
        host: text(),
        port: 22,
        user: text(),
    };
    let account = Account {
        host: text(),
        port: 22,
        user: text(),
    };
    let of_tmux = SavedSession {
        pid: 1,
        start: 2,
        id: 3,
        created: 4,
        name: text(),
        host: text(),
        port: 22,
        user: text(),
    };
    let tmux = SavedTab::Tmux {
        server: id,
        session: of_tmux.clone(),
    };
    let tabs = vec![
        tab.clone(),
        SavedTab::Local(text()),
        SavedTab::Server(id),
        tmux.clone(),
    ];
    let seen = SeenEnd {
        server: id,
        pid: 1,
        start: 2,
        pane: 3,
        stamp: text(),
    };
    let session = SessionState {
        tabs,
        folders: [(id, vec![text()])].into(),
        launch: [(Agent::Claude, text())].into(),
        clipboard: vec![(account.clone(), true)],
        seen: vec![seen.clone()],
        pinned: [(id, vec![text()])].into(),
        ..SessionState::default()
    };
    for (shown, kind) in [
        (format!("{:?}", NodeKind::Folder), "Folder"),
        (format!("{server:?}"), "Server"),
        (format!("{foreign:#?}"), "Foreign"),
        (format!("{record:?}"), "HostRecord"),
        (format!("{tab:?}"), "Address"),
        (format!("{:?}", SavedTab::Server(id)), "Server"),
        (format!("{tmux:?}"), "Tmux"),
        (format!("{of_tmux:?}"), "SavedSession"),
        (format!("{account:?}"), "Account"),
        (format!("{seen:?}"), "SeenEnd"),
        (format!("{session:#?}"), "SessionState"),
        (
            format!("{:?}", parse_address("secret@secret.example").unwrap()),
            "Address",
        ),
    ] {
        assert!(
            shown.starts_with(kind) && !shown.contains("secret"),
            "{shown}"
        );
    }
}

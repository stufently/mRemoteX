//! Names, addresses and users of a file never get into a `Debug` text.

mod common;

use common::server;
use mrx_core::{Document, HostRecord, NodeKind, Protocol, SavedTab, SessionState, parse_address};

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
    let session = SessionState {
        tabs: vec![tab.clone(), SavedTab::Local(text()), SavedTab::Server(id)],
        ..SessionState::default()
    };
    for (shown, kind) in [
        (format!("{:?}", NodeKind::Folder), "Folder"),
        (format!("{server:?}"), "Server"),
        (format!("{foreign:#?}"), "Foreign"),
        (format!("{record:?}"), "HostRecord"),
        (format!("{tab:?}"), "Address"),
        (format!("{:?}", SavedTab::Server(id)), "Server"),
        (format!("{session:?}"), "SessionState"),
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

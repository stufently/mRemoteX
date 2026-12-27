//! One bad entry does not spoil the others.

use mrx_core::{Expect, NodeKind};
use mrx_import::NoteKind;

use crate::check::{contents, node, noted};
use crate::sample::{folder, prod, ssh};

fn long() -> String {
    "x".repeat(4097)
}

#[test]
fn server_without_a_good_address_is_skipped() {
    let at = |name, host: &str| ssh(name).with("Hostname", host);
    let long = long();
    let bad = vec![
        at("none", ""),
        at("blank", " "),
        at("words", "a b"),
        at("long", &long),
        ssh("good"),
    ];
    // Nobody is left who inherits.
    let heir = at("gone", "").heir();
    let list = contents(&[folder("a", bad), folder("b", vec![heir])]);
    assert_eq!(list.import.nodes.len(), 3);
    let names = noted(&list, NoteKind::NoAddress);
    assert_eq!(names, Some(vec!["none", "blank", "gone"]));
    assert_eq!(
        noted(&list, NoteKind::BadAddress),
        Some(vec!["words", "long"])
    );
    assert_eq!(node(&list, "b").own.port, None);
}

#[test]
fn address_is_cleaned() {
    let list = contents(&[ssh("web").with("Hostname", " [2001:db8::1] ")]);
    assert!(matches!(&node(&list, "web").kind,
        NodeKind::Server { host, .. } if host == "2001:db8::1"));
}

#[test]
fn nothing_is_inside_a_server() {
    let inner = folder("web", vec![ssh("inner")]).with("Protocol", "SSH2");
    let web = inner
        .with("Type", "Connection")
        .with("Hostname", "192.0.2.1");
    assert_eq!(contents(&[web, ssh("next")]).import.nodes.len(), 2);
}

#[test]
fn missing_name_is_the_address() {
    let list = contents(&[
        ssh("").with("Hostname", "192.0.2.1"),
        ssh(" \n").with("Hostname", "192.0.2.2"),
        folder("", vec![]),
    ]);
    let names: Vec<_> = list.import.nodes.iter().map(|node| &node.name).collect();
    assert_eq!(names, ["192.0.2.1", "192.0.2.2", "Unnamed"]);
    assert!(list.notes.is_empty());
}

#[test]
fn long_name_is_not_taken() {
    let list = contents(&[
        ssh(&long()).with("Hostname", "192.0.2.1").with("Id", "a"),
        folder(&long(), vec![ssh("web")]).with("Id", "b"),
    ]);
    let names = noted(&list, NoteKind::BadName);
    assert_eq!(names, Some(vec!["192.0.2.1", "Unnamed"]));
    assert_eq!(list.import.nodes.len(), 3);
}

/// Two lines never become one.
#[test]
fn user_and_command_are_one_line() {
    for bad in ["sudo -i\nreboot", "a\tb", "a\u{2028}b", &long()] {
        let web = ssh("web").with("Username", bad).with("Password", "QUFB");
        let list = contents(&[prod(vec![web.with("OpeningCommand", bad)])]);
        let web = node(&list, "web");
        assert!(web.own.user.as_deref() == Some(""));
        assert!(web.own.login_command.is_none());
        let expects = web.expects.as_ref().unwrap();
        assert!(expects.user == Expect::Exactly(None) && expects.command.is_none());
        assert_eq!(noted(&list, NoteKind::BadUser), Some(vec!["web"]));
        assert_eq!(noted(&list, NoteKind::BadCommand), Some(vec!["web"]));
    }
}

#[test]
fn long_texts_of_a_foreign_node() {
    let rdp = |name| ssh(name).with("Protocol", "RDP");
    let list = contents(&[
        rdp("host").with("Hostname", &long()),
        rdp("protocol").with("Protocol", &long()),
    ]);
    assert_eq!(list.import.nodes.len(), 1);
    assert!(matches!(&node(&list, "host").kind,
        NodeKind::Foreign { host, .. } if host.is_empty()));
    assert_eq!(noted(&list, NoteKind::ForeignAddress), Some(vec!["host"]));
    assert_eq!(noted(&list, NoteKind::BadAddress), None);
    assert_eq!(noted(&list, NoteKind::BadProtocol), Some(vec!["protocol"]));
}

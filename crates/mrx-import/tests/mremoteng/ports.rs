//! Ports of servers and folders.

use mrx_core::Expect;
use mrx_import::NoteKind;

use crate::check::{contents, login, node, noted};
use crate::sample::{folder, prod, ssh};

#[test]
fn port_of_a_server() {
    let list = contents(&[prod(vec![
        ssh("own").with("Port", "2200"),
        ssh("heir").heir(),
    ])]);
    assert_eq!(node(&list, "own").own.port, Some(2200));
    assert_eq!(node(&list, "heir").own.port, None);
    let expects = node(&list, "heir").expects.as_ref().unwrap();
    assert!(expects.port == Expect::Exactly(2222));
}

#[test]
fn folder_port_of_rdp_stays_out() {
    let list = contents(&[folder("a", vec![ssh("web")])]);
    assert_eq!(node(&list, "a").own.port, None);
    // Somebody inherits it, even through another folder.
    let inner = folder("b", vec![ssh("web").heir()]).heir();
    let list = contents(&[folder("a", vec![inner])]);
    assert_eq!(node(&list, "a").own.port, Some(3389));
    assert_eq!(node(&list, "b").own.port, None);
}

#[test]
fn bad_port_becomes_22() {
    for port in ["0", "65536", "abc", "", "-1"] {
        let web = ssh("web").with("Port", port);
        let list = contents(&[web]);
        assert_eq!(node(&list, "web").own.port, Some(22));
        assert_eq!(noted(&list, NoteKind::BadPort), Some(vec!["web"]));
    }
    // Only where it counts, and once.
    let heirs = vec![ssh("a").heir(), ssh("b").heir()];
    let used = folder("used", heirs).with("Port", "abc");
    let unused = folder("unused", vec![ssh("c")]).with("Port", "abc");
    let list = contents(&[used, unused]);
    assert_eq!(noted(&list, NoteKind::BadPort), Some(vec!["used"]));
    assert_eq!(
        login(&[folder("f", vec![ssh("a").heir()]).with("Port", "0")], "a").0,
        22
    );
}

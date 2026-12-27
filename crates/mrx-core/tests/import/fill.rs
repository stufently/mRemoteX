//! A second import with passwords gives them to the servers that ask.

use mrx_core::{AuthKind, Document, Expect, ImportNode, NodeKind, SecretKind};

use crate::common::{allow, folder, move_to, save_password, secret, set_host, set_props, use_key};
use crate::file::{FILL, PLAIN, dir, expected, import, list, prod, rdp, web, web_with};
use crate::look::{id, login, own, password};

/// Inherits the port and the user of `prod` and has its own password.
fn guest(value: Option<&str>) -> ImportNode {
    let mut node = match value {
        Some(value) => web_with("web", Some("prod"), value),
        None => web("web", Some("prod")),
    };
    node.own.port = None;
    node.own.user = None;
    expected(&mut node).port = Expect::Exactly(2222);
    expected(&mut node).user = Expect::Exactly(Some("admin".to_owned()));
    node
}

/// Imports without passwords, changes something and imports with them.
fn filled(
    make: impl Fn(Option<&str>) -> ImportNode,
    change: impl FnOnce(&mut Document),
) -> (Document, usize) {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![prod(None), make(None)]));
    change(&mut doc);
    let second = || list(vec![prod(None), make(Some("late"))]);
    let before = doc.clone();
    assert!(!import(&mut doc, PLAIN, second()).changes_anything());
    assert!(before == doc);
    let plan = import(&mut doc, FILL, second());
    assert_eq!((plan.known, plan.passwords), (2, 0));
    (doc, plan.filled)
}

fn win(value: Option<&str>) -> ImportNode {
    rdp(guest(value))
}

#[test]
fn server_that_asks_gets_its_password() {
    let (mut doc, count) = filled(guest, |_| ());
    assert_eq!(count, 1);
    let user = Some("admin".to_owned());
    assert_eq!(login(&doc, "web"), (2222, user, Some("late")));
    // A key that the folder gets later does not take over.
    assert_eq!(own(&doc, "web").auth, Some(AuthKind::Password));

    let again = list(vec![prod(None), guest(Some("newer"))]);
    assert!(!import(&mut doc, FILL, again).changes_anything());
    assert_eq!(password(&doc, "web"), Some("late"));
}

#[test]
fn another_name_or_place_does_not_matter() {
    let (doc, count) = filled(guest, |doc| {
        let other = folder(doc, None, "Other");
        let prod = id(doc, "prod");
        allow(doc, move_to(prod, Some(other)));
    });
    assert_eq!((count, password(&doc, "web")), (1, Some("late")));
}

type Change = fn(&mut Document);

#[test]
fn changed_login_gets_no_password() {
    let changes: [Change; 4] = [
        |doc| {
            let prod = id(doc, "prod");
            set_props(doc, prod, |own| own.port = Some(22));
        },
        |doc| {
            let prod = id(doc, "prod");
            set_props(doc, prod, |own| own.user = Some("root".to_owned()));
        },
        |doc| {
            let web = id(doc, "web");
            set_props(doc, web, |own| own.user = Some(String::new()));
        },
        |doc| {
            let web = id(doc, "web");
            allow(doc, move_to(web, None));
        },
    ];
    for change in changes {
        for make in [guest, win] {
            let (doc, count) = filled(make, change);
            assert_eq!((count, password(&doc, "web")), (0, None));
        }
    }
    let (doc, count) = filled(guest, |doc| {
        let web = id(doc, "web");
        allow(doc, set_host(web, "192.0.2.9"));
    });
    assert_eq!((count, password(&doc, "web")), (0, None));
}

#[test]
fn saved_password_stays() {
    let (doc, count) = filled(guest, |doc| {
        let web = id(doc, "web");
        save_password(doc, web, "mine");
    });
    assert_eq!((count, password(&doc, "web")), (0, Some("mine")));

    let (doc, count) = filled(guest, |doc| {
        let (prod, web) = (id(doc, "prod"), id(doc, "web"));
        save_password(doc, prod, "of the folder");
        allow(doc, secret(web, SecretKind::Password, None));
    });
    assert_eq!((count, password(&doc, "web")), (0, Some("of the folder")));
}

#[test]
fn key_login_gets_no_password() {
    let of_folder: Change = |doc| {
        let prod = id(doc, "prod");
        use_key(doc, prod, "id_test");
    };
    let of_server: Change = |doc| {
        let web = id(doc, "web");
        use_key(doc, web, "id_test");
    };
    for change in [of_folder, of_server] {
        assert_eq!(filled(guest, change).1, 0);
    }
    // A foreign connection does not use the key.
    assert_eq!(filled(win, of_folder).1, 1);
}

#[test]
fn foreign_node_needs_the_same_type_and_address() {
    let (doc, count) = filled(win, |_| ());
    assert_eq!((count, password(&doc, "web")), (1, Some("late")));

    let other = |protocol: &str, host: &str| NodeKind::Foreign {
        protocol: protocol.to_owned(),
        host: host.to_owned(),
    };
    for kind in [
        other("VNC", "192.0.2.30"),
        other("RDP", "192.0.2.31"),
        guest(None).kind,
    ] {
        let mut doc = Document::default();
        import(&mut doc, PLAIN, list(vec![prod(None), win(None)]));
        let mut node = guest(Some("late"));
        node.kind = kind;
        let plan = import(&mut doc, FILL, list(vec![prod(None), node]));
        assert_eq!((plan.filled, password(&doc, "web")), (0, None));
    }

    // The file does not say whose password it is.
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![prod(None), win(None)]));
    let mut node = win(Some("late"));
    expected(&mut node).user = Expect::FromFolder;
    assert_eq!(
        import(&mut doc, FILL, list(vec![prod(None), node])).filled,
        0
    );
}

#[test]
fn folder_gets_no_password() {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![prod(None), dir("eu", None)]));
    let nodes = vec![prod(Some("late")), dir("eu", None)];
    assert!(!import(&mut doc, FILL, list(nodes)).changes_anything());
    assert_eq!(password(&doc, "prod"), None);
}

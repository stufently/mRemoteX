//! The passwords come after the list, and it stays right.

use mrx_core::{AuthKind, Document, SecretSource};
use mrx_import::{Contents, NoteKind};
use secrecy::{ExposeSecret, SecretString};

use crate::check::{contents, give_passwords, import, node, nodes, noted};
use crate::sample::{folder, prod, ssh};

/// How the server is told to log in after an import. None: as its folder says.
fn auth(doc: &Document, name: &str) -> Option<AuthKind> {
    let nodes = nodes(doc);
    let node = nodes.values().find(|node| node.name == name).unwrap();
    node.own.auth
}

fn imported(list: Contents) -> Document {
    let mut doc = Document::default();
    import(&mut doc, list.import, false);
    doc
}

fn sample() -> Contents {
    let own = |name| ssh(name).with("Password", "QUFB");
    contents(&[
        prod(vec![ssh("heir").heir(), ssh("without")]),
        own("own"),
        own("rdp").with("Protocol", "RDP"),
        folder("empty", vec![ssh("poor").heir()]),
    ])
}

#[test]
fn only_a_password_that_is_there_is_used() {
    let mut list = sample();
    give_passwords(&mut list);
    let password = node(&list, "own").password.as_ref().unwrap();
    assert_eq!(password.expose_secret(), "Test-3");
    let doc = imported(list);
    for name in ["heir", "own"] {
        assert_eq!(auth(&doc, name), Some(AuthKind::Password), "{name}");
    }
    for name in ["Prod", "without", "rdp", "empty", "poor"] {
        assert_eq!(auth(&doc, name), None, "{name}");
    }

    let mut list = sample();
    give_passwords(&mut list);
    list.forget_passwords();
    assert!(node(&list, "own").password.is_none());
    let doc = imported(list);
    for name in ["heir", "own"] {
        assert_eq!(auth(&doc, name), None, "{name}");
    }
}

#[test]
fn unread_password_is_asked_for() {
    // Of the folder: none, two lines, empty.
    for (value, is_bad) in [(None, false), (Some("a\nb"), true), (Some(""), false)] {
        let mut list = sample();
        give_passwords(&mut list);
        let value = value.map(|value| (0, SecretString::from(value)));
        let own = (3, SecretString::from("one"));
        let refused = list.set_passwords(value.into_iter().chain([own]));
        assert_eq!(refused, if is_bad { vec![0] } else { vec![] });
        assert!(node(&list, "Prod").password.is_none());
        assert_eq!(node(&list, "Prod").own.password, Some(SecretSource::Ask));
        let doc = imported(list);
        assert_eq!(auth(&doc, "heir"), None);
        assert_eq!(auth(&doc, "own"), Some(AuthKind::Password));
    }
}

/// A number that is not in `passwords` would make a list that nobody takes.
#[test]
fn others_get_none() {
    let mut list = sample();
    let value = |number| (number, SecretString::from("one"));
    assert!(
        list.set_passwords([value(1), value(2), value(5), value(99)])
            .is_empty()
    );
    assert!(list.import.nodes.iter().all(|node| node.password.is_none()));
}

#[test]
fn password_that_is_too_long_is_told() {
    let long = "A".repeat(4100);
    let heir = ssh("heir").heir();
    let list = contents(&[prod(vec![heir]).with("Password", &long)]);
    assert!(list.passwords.is_empty());
    assert_eq!(noted(&list, NoteKind::BadPassword), Some(vec!["Prod"]));
}

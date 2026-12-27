//! The passwords come after the list, and it stays right.

use mrx_core::{AuthKind, SecretSource};
use mrx_import::{Contents, NoteKind};
use secrecy::{ExposeSecret, SecretString};

use crate::check::{contents, give_passwords, node, noted};
use crate::sample::{folder, prod, ssh};

fn auth(list: &Contents, name: &str) -> Option<AuthKind> {
    node(list, name).own.auth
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
    for name in ["heir", "own"] {
        assert_eq!(auth(&list, name), None);
    }
    give_passwords(&mut list);
    for name in ["heir", "own"] {
        assert_eq!(auth(&list, name), Some(AuthKind::Password), "{name}");
    }
    for name in ["Prod", "without", "rdp", "empty", "poor"] {
        assert_eq!(auth(&list, name), None, "{name}");
    }
    let password = node(&list, "own").password.as_ref().unwrap();
    assert_eq!(password.expose_secret(), "Test-3");

    list.forget_passwords();
    assert_eq!(auth(&list, "heir"), None);
    assert!(node(&list, "own").password.is_none());
}

#[test]
fn unread_password_is_asked_for() {
    let mut list = sample();
    give_passwords(&mut list);
    // Of the folder: none, two lines, empty.
    for value in [None, Some("a\nb"), Some("")] {
        let value = value.map(|value| (0, SecretString::from(value)));
        let is_bad = value
            .as_ref()
            .is_some_and(|(_, it)| it.expose_secret().contains('\n'));
        let own = (3, SecretString::from("one"));
        let refused = list.set_passwords(value.into_iter().chain([own]));
        assert_eq!(refused, if is_bad { vec![0] } else { vec![] });
        assert!(node(&list, "Prod").password.is_none());
        assert_eq!(node(&list, "Prod").own.password, Some(SecretSource::Ask));
        assert_eq!(auth(&list, "heir"), None);
        assert_eq!(auth(&list, "own"), Some(AuthKind::Password));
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

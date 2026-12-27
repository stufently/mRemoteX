//! One password that cannot be read or saved does not spoil the others.

use mrx_core::SecretSource;
use mrx_import::{ConfCons, Contents, FileKey, NoteKind};
use secrecy::ExposeSecret;

use crate::check::{node, noted};
use crate::sample::{Item, prod, ssh};
use crate::seal::{DEFAULT, seal, seal_with, sealed};

fn read(items: &[Item]) -> (Contents, FileKey) {
    let file = ConfCons::open(sealed(items).as_bytes()).ok().unwrap();
    let key = file.key(None).ok().unwrap();
    let mut contents = file.contents(Some(&key)).ok().unwrap();
    contents.read_passwords(&key, &|_, _| true).unwrap();
    (contents, key)
}

fn password<'a>(contents: &'a Contents, name: &str) -> Option<&'a str> {
    let password = node(contents, name).password.as_ref();
    password.map(|value| value.expose_secret())
}

fn with(name: &str, password: &str) -> Item {
    ssh(name).with("Password", password)
}

#[test]
fn others_are_still_read() {
    let good = seal("Test-Pass-1", DEFAULT);
    let mut changed = good.clone().into_bytes();
    changed[50] = if changed[50] == b'A' { b'B' } else { b'A' };
    let changed = String::from_utf8(changed).unwrap();
    let foreign = seal("Test-Pass-1", "Test-Master-1");
    let not_text = seal_with(b"\xFF", DEFAULT, 1000);
    let lines = seal("one\ntwo", DEFAULT);
    let bad = [
        ("changed", changed.as_str()),
        ("cut", &good[..60]),
        ("words", "not base64"),
        ("foreign", &foreign),
        ("binary", &not_text),
        ("lines", &lines),
    ];
    let mut items = vec![with("first", &good)];
    items.extend(bad.map(|(name, password)| with(name, password)));
    items.push(with("last", &good));
    let (contents, _) = read(&items);
    for name in ["first", "last"] {
        assert_eq!(password(&contents, name), Some("Test-Pass-1"));
    }
    for (name, _) in bad {
        assert_eq!(password(&contents, name), None, "{name}");
        let own = &node(&contents, name).own;
        assert_eq!(own.password, Some(SecretSource::Ask), "{name}");
    }
    let names = bad.map(|(name, _)| name).to_vec();
    assert_eq!(noted(&contents, NoteKind::BadPassword), Some(names));
}

#[test]
fn password_of_a_folder_is_read() {
    let folder = prod(vec![ssh("heir").heir()]);
    let (contents, _) = read(&[folder.with("Password", &seal("Test-Pass-1", DEFAULT))]);
    assert_eq!(password(&contents, "Prod"), Some("Test-Pass-1"));
    assert_eq!(password(&contents, "heir"), None);
}

#[test]
fn empty_password_is_none() {
    let (contents, _) = read(&[with("web", &seal("", DEFAULT))]);
    assert_eq!(password(&contents, "web"), None);
    assert!(contents.notes.is_empty());
}

/// The note about a password that is too long came with the list.
#[test]
fn notes_are_not_doubled() {
    let long = "A".repeat(4100);
    let (mut contents, key) = read(&[with("long", &long), with("bad", "AAAA")]);
    contents.read_passwords(&key, &|_, _| true).unwrap();
    let kind = NoteKind::BadPassword;
    assert_eq!(noted(&contents, kind.clone()), Some(vec!["long", "bad"]));
    contents.forget_passwords();
    assert_eq!(noted(&contents, kind.clone()), Some(vec!["long"]));

    let (mut contents, _) = read(&[with("bad", "AAAA")]);
    contents.forget_passwords();
    assert_eq!(noted(&contents, kind), None);
}

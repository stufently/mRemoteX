//! Files that another implementation has encrypted, see `scripts/confcons_vectors.py`.

use mrx_core::Document;
use mrx_import::{ConfCons, Contents, OpenError, Protection};
use secrecy::{ExposeSecret, SecretString};

use crate::check::{import, read_with};

const STANDARD: &[u8] = include_bytes!("../data/standard.xml");
const MASTER: &[u8] = include_bytes!("../data/master.xml");
const LATIN1: &[u8] = include_bytes!("../data/latin1.xml");
const FULL: &[u8] = include_bytes!("../data/full.xml");
const ITERATIONS: &[u8] = include_bytes!("../data/iterations.xml");

fn passwords(contents: &Contents) -> Vec<(&str, Option<&str>)> {
    let nodes = contents.import.nodes.iter();
    nodes
        .map(|node| {
            let password = node.password.as_ref();
            (node.name.as_str(), password.map(|it| it.expose_secret()))
        })
        .collect()
}

#[test]
fn every_file_is_read() {
    let cases = [
        (STANDARD, None),
        (MASTER, Some("Test-Master-1")),
        (LATIN1, Some("Geheim-ß1")),
        (FULL, Some("Test-Master-1")),
        (ITERATIONS, None),
    ];
    for (bytes, master) in cases {
        let file = ConfCons::open(bytes).ok().unwrap();
        let expected = match master {
            None => Protection::Standard,
            Some(_) => Protection::Master,
        };
        assert_eq!(file.protection(), expected);
        assert_eq!(file.is_fully_encrypted(), bytes == FULL);
        let master = master.map(SecretString::from);
        let key = file.key(master.as_ref()).ok().unwrap();
        let mut contents = read_with(&file, Some(&key));
        contents.read_passwords(&key, &|_, _| true).unwrap();
        assert!(contents.notes.is_empty());
        let expected = [
            ("Prod", Some("Test-Pass-1")),
            ("web-01", None),
            ("web-02", Some("Пароль<&>2")),
            ("win-01", Some("Rdp-Pass-1")),
        ];
        assert!(passwords(&contents) == expected);
        let plan = import(&mut Document::default(), contents.import, false);
        assert_eq!(plan.passwords, 3);
    }
}

#[test]
fn whole_file_needs_the_password() {
    let file = ConfCons::open(FULL).ok().unwrap();
    assert_eq!(file.contents(None).err(), Some(OpenError::NeedsPassword));
    assert!(file.key(None).is_err());
}

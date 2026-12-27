//! Files that are encrypted as a whole. What is inside is checked like any other file.

use std::time::{Duration, Instant};

use mrx_import::{ConfCons, OpenError};

use crate::check::{read_bytes, read_with};
use crate::sample::{content, folder, prod, ssh, xml, xml_with};
use crate::seal::{DEFAULT, root, seal, seal_with, sealed_whole};

fn error(file: &str) -> OpenError {
    let file = ConfCons::open(file.as_bytes()).ok().unwrap();
    let key = file.key(None).ok().unwrap();
    let begin = Instant::now();
    let error = file.contents(Some(&key)).err().unwrap();
    assert!(begin.elapsed() < Duration::from_secs(10));
    error
}

/// Of what is encrypted. The place inside would mean nothing to anybody.
fn damaged(file: &str) -> OpenError {
    let before = &file[..file.rfind("\">").unwrap() + 2];
    let line = u32::try_from(before.lines().count()).unwrap();
    let last = before.lines().last().unwrap();
    let column = u32::try_from(last.chars().count() + 1).unwrap();
    OpenError::Damaged { line, column }
}

/// With text right after the root, so that its place is known.
fn whole(inside: &str) -> String {
    sealed_whole(inside).replace(">\nBw", ">Bw")
}

#[test]
fn it_is_the_same_as_an_open_file() {
    let items = [
        folder("a", vec![prod(vec![ssh("heir").heir()])]),
        ssh("web").with("Password", &seal("Test-Pass-1", DEFAULT)),
    ];
    let file = ConfCons::open(sealed_whole(&content(&items)).as_bytes());
    let file = file.ok().unwrap();
    let key = file.key(None).ok().unwrap();
    let inside = read_with(&file, Some(&key));
    let open = read_bytes(xml(&items).as_bytes());
    assert!(inside.passwords == open.passwords);
    let origins = |nodes: Vec<mrx_core::ImportNode>| -> Vec<_> {
        nodes.into_iter().map(|node| node.origin).collect()
    };
    assert!(origins(inside.import.nodes) == origins(open.import.nodes));
}

#[test]
fn spaces_around_the_text_do_not_count() {
    let text = seal("<Node Type=\"Container\"/>", DEFAULT);
    let (first, second) = text.split_at(40);
    let file = xml_with(
        "2.9",
        &root(DEFAULT, 1000, true),
        &format!(" {first}\r\n{second}\n"),
    );
    let file = ConfCons::open(file.as_bytes()).ok().unwrap();
    let key = file.key(None).ok().unwrap();
    assert_eq!(read_with(&file, Some(&key)).import.nodes.len(), 1);
}

#[test]
fn file_without_connections_is_empty() {
    for (inside, count) in [
        ("", 0),
        (" \r\n", 0),
        ("\u{feff}<Node Type=\"Container\"/>\n", 1),
        ("<Node Type=\"Container\"/><!-- text -->", 1),
    ] {
        let file = ConfCons::open(whole(inside).as_bytes()).ok().unwrap();
        let key = file.key(None).ok().unwrap();
        assert_eq!(read_with(&file, Some(&key)).import.nodes.len(), count);
    }
}

#[test]
fn damage_has_the_place_of_the_encrypted_text() {
    for inside in [
        "<!DOCTYPE a [<!ENTITY b \"c\">]><Node/>",
        "<Node>",
        "</Node>",
        "<Node a=\"\" a=\"\"/>",
        "</Connections><Connections>",
        "&b;",
        "garbage",
        "<Node/>garbage<Node/>",
        "<![CDATA[garbage]]>",
    ] {
        let file = whole(inside);
        assert_eq!(error(&file), damaged(&file), "{inside}");
    }
    let body = seal("<Node/>", DEFAULT);
    let not_text = seal_with(b"\xFF", DEFAULT, 1000);
    // mRemoteNG encrypts UTF-8 and nothing else.
    let utf16 = "\u{feff}<Node/>".encode_utf16().flat_map(u16::to_le_bytes);
    let utf16 = seal_with(&utf16.collect::<Vec<_>>(), DEFAULT, 1000);
    for body in [
        "",
        "AAAA",
        "not base64",
        &not_text,
        &utf16,
        &body.replacen('w', "x", 1),
    ] {
        let file =
            xml_with("2.9", &root(DEFAULT, 1000, true), "").replace(">\n</", &format!(">{body}</"));
        assert!(matches!(error(&file), OpenError::Damaged { .. }), "{body}");
    }
}

#[test]
fn every_limit_holds_inside() {
    let node = "<Node Type=\"Connection\" Protocol=\"SSH2\" Hostname=\"192.0.2.1\"/>";
    assert_eq!(error(&whole(&node.repeat(15_001))), OpenError::TooMany);
    assert_eq!(error(&whole(&"<a/>".repeat(200_000))), OpenError::TooMany);

    let servers = (0..3000).map(|number| ssh(&number.to_string()).heir());
    let long = prod(servers.collect()).with("OpeningCommand", &"x".repeat(4096));
    assert_eq!(error(&whole(&content(&[long]))), OpenError::TooMany);

    let mut attributes = String::new();
    for number in 0..60_000 {
        attributes += &format!(" a{number}=\"\"");
    }
    let file = whole(&format!("<Node{attributes}/>\n").repeat(30));
    assert_eq!(error(&file), damaged(&file));
}

//! Files that are made to be big in one way or another.

use std::time::{Duration, Instant};

use mrx_import::{ConfCons, OpenError};

use crate::check::{contents, read};
use crate::sample::{PLAIN, folder, prod, ssh, xml, xml_with};

fn error(xml: &str) -> OpenError {
    let begin = Instant::now();
    let file = ConfCons::open(xml.as_bytes());
    let error = file.and_then(|file| file.contents(None)).err().unwrap();
    assert!(begin.elapsed() < Duration::from_secs(10));
    error
}

#[test]
fn number_of_entries_has_a_limit() {
    let node = "<Node Type=\"Connection\" Protocol=\"SSH2\" Hostname=\"192.0.2.1\"/>";
    let file = xml_with("2.9", PLAIN, &node.repeat(15_000));
    assert_eq!(read(&file).import.nodes.len(), 15_000);
    let file = xml_with("2.9", PLAIN, &node.repeat(15_001));
    assert_eq!(error(&file), OpenError::TooMany);
    // Other elements count, too.
    let file = xml_with("2.9", PLAIN, &"<a/>".repeat(200_000));
    assert_eq!(error(&file), OpenError::TooMany);
}

#[test]
fn long_chain_does_not_fill_the_stack() {
    for node in ["<Node>", "<Node Type=\"Container\">", "<a>"] {
        let count = 100_000;
        let chain = node.repeat(count);
        let end = if node == "<a>" { "</a>" } else { "</Node>" };
        let file = xml_with("2.9", PLAIN, &(chain.clone() + &end.repeat(count)));
        if node == "<a>" {
            assert!(read(&file).import.nodes.is_empty());
        } else {
            assert_eq!(error(&file), OpenError::TooMany);
        }
        let open = xml_with("2.9", PLAIN, &chain);
        assert!(matches!(error(&open), OpenError::Damaged { .. }));
    }
}

/// The program leaves out what is too deep.
#[test]
fn deep_folders_are_read() {
    let mut item = ssh("last").heir();
    for number in 0..100 {
        item = folder(
            &format!("f{number}"),
            vec![item, ssh(&format!("s{number}"))],
        )
        .heir();
    }
    assert_eq!(contents(&[item]).import.nodes.len(), 201);
}

#[test]
fn text_that_many_inherit_has_a_limit() {
    let servers = |count: usize| {
        let servers = (0..count).map(|number| ssh(&number.to_string()).heir());
        prod(servers.collect()).with("OpeningCommand", &"x".repeat(4096))
    };
    assert_eq!(contents(&[servers(1000)]).import.nodes.len(), 1001);
    assert_eq!(error(&xml(&[servers(3000)])), OpenError::TooMany);
}

/// Each of them would keep the parser busy for minutes, or fill the memory.
#[test]
fn slow_files_are_refused_at_once() {
    let mut attributes = String::new();
    for number in 0..60_000 {
        attributes += &format!(" a{number}=\"\"");
    }
    let many = format!("<Node{attributes}/>\n").repeat(30);
    let mut namespaces = String::new();
    for number in 0..60_000 {
        namespaces += &format!("<a xmlns:n{number}=\"{number}\">");
    }
    for content in [many, namespaces] {
        let file = xml_with("2.9", PLAIN, &content);
        assert!(matches!(error(&file), OpenError::Damaged { .. }));
    }
}

/// None of this is an attribute.
#[test]
fn signs_in_texts_do_not_count() {
    let signs = "= xmlns ' ".repeat(2000);
    let server = ssh("web").with("Notes", &signs).with("Panel", "a > b");
    let content = format!("<!-- <a {signs} --><![CDATA[<a {signs}]]><?x <a {signs}?>");
    let file = xml(&[server]).replace("</mrng:", &(content + "</mrng:"));
    assert_eq!(read(&file).import.nodes.len(), 1);
}

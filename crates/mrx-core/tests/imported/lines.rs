//! Texts of a file that must be one line.

use super::*;

#[test]
fn description_is_one_line() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let web = server(&mut doc, Some(prod), "web");
    for id in [prod, web] {
        run(&mut doc, describe(id, "a\r\nb"));
        assert_eq!(description(&doc, id), "a b");
    }
    let longest = "x".repeat(4096);
    run(&mut doc, describe(web, &longest));
    assert_eq!(description(&doc, web), longest);
    let error = refused(&mut doc, describe(web, &(longest.clone() + "x")));
    assert_eq!(error, CommandError::BadDescription);
    // The limit is for what is kept.
    run(&mut doc, describe(web, &(longest.clone() + "\r\n")));
    run(&mut doc, describe(web, ""));
    assert_eq!(description(&doc, web), "");
    run(&mut doc, Command::Remove { id: web });
    let gone = describe(web, "a");
    assert_eq!(refused(&mut doc, gone), CommandError::NoSuchNode);

    for bad in ["a\nb", &(longest + "x")] {
        let mut list = nodes(&doc.tree, None);
        list[0].description = bad.to_owned();
        assert!(Tree::from_nodes(list) == Err(BadNode(prod)));
    }
}

#[test]
fn a_run_of_control_characters_is_one_space() {
    for (text, line) in [
        ("", ""),
        ("a b", "a b"),
        ("a  b", "a  b"),
        ("a\r\n\t\0b\nc", "a b c"),
        ("a\u{2028}b", "a b"),
        ("\r\n a \n", "a"),
        ("\n", ""),
    ] {
        assert_eq!(clean_line(text), line, "{text:?}");
    }
}

#[test]
fn a_foreign_connection_can_have_any_line_as_its_host() {
    let mut doc = Document::default();
    let win = server(&mut doc, None, "win");
    let check = |protocol: &str, host: &str| {
        let mut list = nodes(&doc.tree, None);
        let (protocol, host) = (protocol.to_owned(), host.to_owned());
        list[0].kind = NodeKind::Foreign { protocol, host };
        match Tree::from_nodes(list) {
            Ok(_) => true,
            Err(bad) => {
                assert_eq!(bad, BadNode(win));
                false
            }
        }
    };
    let long = "x".repeat(4097);
    assert!(check("RDP", "") && check("HTTPS", "https://192.0.2.30/a b"));
    assert!(check("RDP", &long[1..]) && check(&long[1..], "a"));
    for (protocol, host) in [
        ("", "a"),
        ("RDP\n", "a"),
        ("RDP", "a\nb"),
        ("RDP", long.as_str()),
        (&long, "a"),
    ] {
        assert!(!check(protocol, host), "{protocol:?} {host:?}");
    }
}

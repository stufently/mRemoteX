//! Links of a program whose text is the address itself, or only a part of it.

use super::*;

/// Agents break a long address themselves and give each row the whole one. A row can begin like a
/// name.
#[test]
fn the_rows_of_an_address_name_no_other_host() {
    let address = "https://example.com/a/bank.com/c";
    let link = |id: &str, text: &str| format!("\x1b]8;{id};{address}{ST}{text}\x1b]8;;{ST}");
    let other = Some(Doubt::OtherText);
    for (name, output, doubt) in [
        (
            "with a name",
            link("id=1", "https://example.com/a/") + "\r\n  " + &link("id=1", "bank.com/c"),
            None,
        ),
        (
            "without",
            link("", "https://exam") + &link("", "ple.com/a/") + "\r\n  " + &link("", "bank.com/c"),
            None,
        ),
        (
            "in another pane",
            link("id=1", "https://example.com/a/") + "│\r\n│" + &link("id=1", "bank.com/c"),
            other,
        ),
        (
            "twice",
            link("id=1", address) + "\r\n" + &link("id=1", address),
            None,
        ),
        (
            "not in the next row",
            link("id=1", "https://example.com/a/") + "\r\n\n" + &link("id=1", "bank.com/c"),
            other,
        ),
        (
            "after other text",
            link("id=1", "https://example.com/a/") + " and\r\n" + &link("id=1", "bank.com/c"),
            other,
        ),
        (
            "behind other text",
            link("id=1", "https://example.com/a/") + "\r\n- " + &link("id=1", "bank.com/c"),
            other,
        ),
        (
            "alone",
            "\r\n".to_owned() + &link("id=1", "bank.com/c"),
            other,
        ),
        (
            "after another part",
            link("id=1", "https://example.com/") + "\r\n" + &link("id=1", "bank.com/c"),
            other,
        ),
    ] {
        let t = term(40, 5, &output);
        let found = (0..3).find_map(|row| t.link_at(row, 2)).unwrap();
        assert!(is_doubtful(&found, doubt), "{name}");
        assert!(t.link_at(1, 3).is_none_or(|link| link == found), "{name}");
    }
}

/// The start of an address is no name of its host: `https://bank.com` of `https://bank.com.evil.example`.
#[test]
fn a_part_of_the_host_names_another_one() {
    let other = Some(Doubt::OtherText);
    for (text, doubt) in [
        ("https://bank.com", other),
        ("https://bank.com.evil", other),
        ("https://bank.com.evil.example", None),
        ("https://bank.com.evil.example/a", None),
        // The terminal has wrapped it, and a program has broken it.
        ("          https://bank.com.evil.example/", None),
        ("https://bank.com.\r\nevil.example/", other),
        ("               https://bank.com\r\n.evil.example/", other),
    ] {
        let address = "https://bank.com.evil.example/ab";
        let (space, text) = text.split_at(text.find("https").unwrap());
        let output = format!("{space}\x1b]8;id=1;{address}{ST}{text}\x1b]8;;{ST}");
        let found = term(31, 5, &output);
        let found = (0..31).find_map(|col| found.link_at(0, col)).unwrap();
        assert!(is_doubtful(&found, doubt), "{text}");
    }
}

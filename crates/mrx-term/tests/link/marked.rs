//! Links whose address is not in the text.

use super::*;

const ADDRESS: &str = "https://example.com/a";

#[test]
fn the_address_comes_from_the_program() {
    let t = term(80, 3, &format!("x{}y", marked(ADDRESS, "a b")));
    for col in 1..=3 {
        let found = t.link_at(0, col).unwrap();
        assert_eq!(found.address.as_str(), ADDRESS);
        assert!(found.cells == [(0, 1, 3)] && is_doubtful(&found, None));
    }
    assert_eq!(address_at(&t, 0, 0), None);
    assert_eq!(address_at(&t, 0, 4), None);
}

#[test]
fn parts_with_one_name_are_one_link() {
    let part = |id: &str| format!("\x1b]8;id={id};{ADDRESS}{ST}ab\x1b]8;;{ST}");
    let t = term(
        4,
        4,
        &format!("{}--{}\r\n{}", part("1"), part("1"), part("2")),
    );
    assert!(t.link_at(0, 0).unwrap().cells == [(0, 0, 1), (1, 0, 1)]);
    assert!(t.link_at(2, 0).unwrap().cells == [(2, 0, 1)]);
}

#[test]
fn a_bad_address_is_no_link_whatever_the_text_says() {
    for address in ["file:///C:/a.exe", "https://bank.com@evil.com/", "calc.exe"] {
        let t = term(80, 2, &marked(address, "https://example.com/"));
        assert_eq!(address_at(&t, 0, 3), None, "{address}");
    }
}

#[test]
fn hidden_text_is_no_link() {
    let t = term(80, 2, &marked(ADDRESS, "a\x1b[8mbc\x1b[0md"));
    assert!(t.link_at(0, 0).unwrap().cells == [(0, 0, 0), (0, 3, 3)]);
    assert_eq!(address_at(&t, 0, 1), None);
    // Both halves of a wide character.
    let t = term(80, 2, &marked(ADDRESS, "a\x1b[8m漢\x1b[0md"));
    assert!(t.link_at(0, 0).unwrap().cells == [(0, 0, 0), (0, 3, 3)]);
    for col in 1..=2 {
        assert_eq!(address_at(&t, 0, col), None);
    }
}

/// The window leaves empty cells at the end of a line out, so nobody would see a link there.
#[test]
fn only_what_is_drawn_belongs_to_the_link() {
    let t = term(80, 3, &marked(ADDRESS, "a b  "));
    assert!(t.link_at(0, 0).unwrap().cells == [(0, 0, 2)]);
    assert_eq!(address_at(&t, 0, 3), None);
    assert_eq!(
        address_at(&term(80, 3, &marked(ADDRESS, "   ")), 0, 1),
        None
    );
    // With a background, or with text after them, they are drawn.
    for output in [marked(ADDRESS, "a\x1b[44m  "), marked(ADDRESS, "a  ") + "x"] {
        assert!(term(80, 3, &output).link_at(0, 2).unwrap().cells == [(0, 0, 2)]);
    }
}

#[test]
fn a_text_that_names_another_host_is_doubtful() {
    let other = Some(Doubt::OtherText);
    for (text, doubt) in [
        ("click", None),
        ("v1.2.3 e.g. a/b", None),
        ("https://example.com/other", None),
        ("example.com", None),
        ("www.example.com/x", None),
        ("HTTPS://EXAMPLE.COM", None),
        ("https://bank.com/", other),
        ("see (https://bank.com).", other),
        ("bank.com", other),
        ("www.bank.com/login", other),
        ("bank.com:443", other),
        ("10.0.0.1", other),
        ("https://bank.com@example.com/", other),
        ("example.com.evil.org", other),
        ("bank.xn--p1ai", other),
        ("https://ex\u{430}mple.com/", other),
        // Nobody sees what is between the letters.
        ("bank\u{200b}.com", other),
    ] {
        let found = term(80, 2, &marked(ADDRESS, text)).link_at(0, 0).unwrap();
        assert!(is_doubtful(&found, doubt), "{text}");
    }
    // Over two rows, and at the edge: the address does not come from the text.
    let found = term(5, 4, &marked(ADDRESS, "bank.comab"))
        .link_at(1, 0)
        .unwrap();
    assert!(is_doubtful(&found, other));
    let found = term(5, 4, &marked(ADDRESS, "click")).link_at(0, 0).unwrap();
    assert!(is_doubtful(&found, None));
}

/// Such a character leaves a cell empty at the end of the row, and that is no end of a name.
#[test]
fn a_name_goes_on_with_a_wide_character_in_the_next_row() {
    let written = term(6, 3, &marked(ADDRESS, "bank.中国"));
    let mut resized = term(20, 3, &marked(ADDRESS, "bank.中国"));
    resized.resize(GridSize::new(6, 3));
    // Its first row has gone into the scrollback.
    resized.scroll_lines(1);
    // A program can also move the cursor by itself.
    let part = |text: &str| format!("\x1b]8;id=1;{ADDRESS}{ST}{text}\x1b]8;;{ST}");
    let placed = term(6, 3, &(part("bank.") + "\x1b[2;1H" + &part("中国")));
    for (name, t) in [
        ("written", written),
        ("resized", resized),
        ("placed", placed),
    ] {
        assert_eq!(t.screen().line_text(0), "bank.", "{name}");
        assert_eq!(t.screen().line_text(1), "中国", "{name}");
        let found = t.link_at(1, 0).unwrap();
        assert!(is_doubtful(&found, Some(Doubt::OtherText)), "{name}");
        // The empty cell is not drawn.
        assert!(found.cells == [(0, 0, 4), (1, 0, 3)], "{name}");
    }
}

#[test]
fn a_link_of_many_parts_ends_where_its_rows_do() {
    let part = |text: &str| format!("\x1b]8;id=1;{ADDRESS}{ST}{text}\x1b]8;;{ST}");
    let row = |parts: usize| (part("a") + "-").repeat(parts) + &part("b   ");
    let t = term(
        80,
        3,
        &(row(30) + "\r\n" + &part("   ") + "\r\n" + &row(10)),
    );
    let cells = |row: u16, parts: u16| (0..=parts).map(move |at| (row, at * 2, at * 2));
    let expected: Vec<_> = cells(0, 30).chain(cells(2, 10)).collect();
    assert!(t.link_at(0, 0).unwrap().cells == expected);
    assert_eq!(address_at(&t, 0, 61), None);
}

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

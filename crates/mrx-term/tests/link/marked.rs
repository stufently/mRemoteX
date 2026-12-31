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

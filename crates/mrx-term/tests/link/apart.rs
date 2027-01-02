//! Rows that only look like one address.

use super::*;

#[test]
fn rows_that_do_not_belong_together_stay_apart() {
    for (name, upper, lower) in [
        (
            "another address",
            "https://a.example/ab",
            "https://b.example/1",
        ),
        (
            "one in brackets",
            "https://a.example/ab",
            "(https://b.example/1",
        ),
        ("www", "https://a.example/ab", "www.b.example/1"),
        ("in capitals", "https://a.example/ab", "WWW.b.example/1"),
        ("no scheme", "https://a.example/ab", "b.example.com/1"),
        (
            "no scheme, in brackets",
            "https://a.example/ab",
            "(b.example.com/1)",
        ),
        ("a point of a list", "https://a.example/ab", "- b/1"),
        ("a number", "https://a.example/ab", "2. b/1"),
        ("two points", "- https://a.example/", "- b/1"),
        ("more space", "https://a.example/ab", "  b/1"),
        ("less space", " https://a.example/a", "b/1"),
        ("an empty row", "https://a.example/ab", ""),
        ("another color", "https://a.example/ab", "\x1b[32mb/1"),
        ("another pane", "ab│https://a.example", "abc│b/1"),
        ("a line", "https://a.example/ab", "────────────"),
        ("the next part had place", "https://a.example/", "b/c"),
        ("not full", "https://a.example", "b/1"),
    ] {
        let t = term(20, 4, &format!("{upper}\r\n{lower}"));
        let found = t.link_at(0, 9).unwrap();
        assert!(found.cells.iter().all(|(row, ..)| *row == 0), "{name}");
        assert!(!found.address.as_str().ends_with("b/1"), "{name}");
        let first = t.link_at(1, lower.chars().take_while(|c| *c == '(').count() as u16);
        assert!(
            first.is_none_or(|link| link.address.as_str().contains("b.example")),
            "{name}"
        );
    }
}

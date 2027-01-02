//! Addresses that a program has broken over several rows, as Claude and Codex draw them.

use super::*;

const JOINED: Option<Doubt> = Some(Doubt::Joined);
const CUT: Option<Doubt> = Some(Doubt::MayBeCut);

/// Checks the link of the first row, and that each cell of it gives the same one.
fn check(name: &str, cols: u16, rows: &[&str], path: &str, doubt: Option<Doubt>) {
    let t = term(cols, rows.len() as u16 + 1, &rows.join("\r\n"));
    let column = rows[0].chars().collect::<Vec<_>>();
    let column = column
        .windows(4)
        .position(|part| part == ['h', 't', 't', 'p']);
    let found = t.link_at(0, column.unwrap() as u16).unwrap();
    assert_eq!(
        found.address.as_str(),
        format!("https://a.example/{path}"),
        "{name}"
    );
    assert_eq!(found.doubt, doubt, "{name}");
    let mut count = 0;
    for &(row, first, last) in &found.cells {
        for col in first..=last {
            assert!(
                t.link_at(row, col).is_some_and(|link| link == found),
                "{name} {row} {col}"
            );
            count += 1;
        }
    }
    // Nothing else is underlined: no border, no space before a row.
    assert_eq!(count, found.address.as_str().len(), "{name}");
}

#[test]
fn rows_that_belong_together_are_one_link() {
    for (name, cols, rows) in [
        (
            "Claude",
            24,
            &[
                "● See https://a.example/",
                "  aaaaaaaaaaaaaaaaaaaaaa",
                "  b/c1 for more.",
            ][..],
        ),
        (
            "a point of a list",
            24,
            &[
                "  - x https://a.example/",
                "    aaaaaaaaaaaaaaaaaaaa",
                "    aab/c1",
            ],
        ),
        (
            "a quotation",
            24,
            &[
                "  ▎ x https://a.example/",
                "  ▎ aaaaaaaaaaaaaaaaaaaa",
                "  ▎ aab/c1",
            ],
        ),
        (
            "under the address",
            24,
            &[
                "a     https://a.example/",
                "      aaaaaaaaaaaaaaaaaa",
                "      aaaab/c1",
            ],
        ),
        (
            "a table",
            32,
            &[
                "│ x    │ https://a.example/a │ y",
                "│      │ aaaaaaaaaaaaaaaaaaa │",
                "│      │ aab/c1              │",
            ],
        ),
        (
            "between panes of tmux",
            30,
            &[
                "abc│See https://a.example/│abc",
                "abc│aaaaaaaaaaaaaaaaaaaaaa│abc",
                "abc│b/c1                  │abc",
            ],
        ),
        // It breaks after a slash if the next part has no place.
        (
            "Codex",
            27,
            &["  https://a.example/", "  aaaaaaaaaaaaaaaaaaaaaab/", "  c1"],
        ),
        (
            "a margin",
            25,
            &[
                "a     https://a.example/",
                "      aaaaaaaaaaaaaaaaaa",
                "      aaaab/c1",
            ],
        ),
    ] {
        check(name, cols, rows, "aaaaaaaaaaaaaaaaaaaaaab/c1", None);
    }
}

#[test]
fn what_may_be_the_next_word_is_a_question() {
    for (name, rows, path, doubt) in [
        (
            "a word",
            ["see", "https://a.example/ab", "next one"],
            "abnext",
            JOINED,
        ),
        (
            "a number",
            ["see", "https://a.example/ab", "2027"],
            "ab2027",
            JOINED,
        ),
        (
            "after a full stop",
            ["see", "https://a.example/a.", "b/c1"],
            "a.b/c1",
            JOINED,
        ),
        // It would have had place in a row of its own.
        (
            "a short one",
            ["see", "ab https://a.example", "/b/1"],
            "b/1",
            JOINED,
        ),
        (
            "a part of the host",
            ["see", "abcd https://a.examp", "le/aaaaaaaaaaaaa1"],
            "aaaaaaaaaaaaa1",
            JOINED,
        ),
        (
            "an address in it",
            ["see", "https://a.example/ab", "&u=https://b.example"],
            "ab&u=https://b.example",
            JOINED,
        ),
        (
            "full again",
            ["see", "https://a.example/ab", "aaaaaaaaaaaaaaaaaaa1"],
            "abaaaaaaaaaaaaaaaaaaa1",
            CUT,
        ),
    ] {
        check(name, 20, &rows[1..], path, doubt);
    }
}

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

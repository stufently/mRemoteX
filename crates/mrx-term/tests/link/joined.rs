//! Addresses that a program has broken over several rows, as Claude and Codex draw them.

use super::*;

/// Checks the link of the first row, and that each cell of it gives the same one. It is never sure: the
/// rows could be lines of their own.
fn check(name: &str, cols: u16, rows: &[&str], path: &str) {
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
    assert!(is_doubtful(&found, Some(Doubt::Joined)), "{name}");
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
                "  a/1aaaaaaaaaaaaaaaaaaa",
                "  b/c1 for more.",
            ][..],
        ),
        (
            "a point of a list",
            24,
            &[
                "  - x https://a.example/",
                "    a/1aaaaaaaaaaaaaaaaa",
                "    aab/c1",
            ],
        ),
        (
            "a number",
            24,
            &[
                " 1. x https://a.example/",
                "    a/1aaaaaaaaaaaaaaaaa",
                "    aab/c1",
            ],
        ),
        (
            "a quotation",
            24,
            &[
                "  ▎ x https://a.example/",
                "  ▎ a/1aaaaaaaaaaaaaaaaa",
                "  ▎ aab/c1",
            ],
        ),
        (
            "under the address",
            24,
            &[
                "a     https://a.example/",
                "      a/1aaaaaaaaaaaaaaa",
                "      aaaab/c1",
            ],
        ),
        (
            "a table",
            32,
            &[
                "│ x    │ https://a.example/a │ y",
                "│      │ /1aaaaaaaaaaaaaaaaa │",
                "│      │ aab/c1              │",
            ],
        ),
        (
            "between panes of tmux",
            30,
            &[
                "abc│See https://a.example/│abc",
                "abc│a/1aaaaaaaaaaaaaaaaaaa│abc",
                "abc│b/c1                  │abc",
            ],
        ),
        // It breaks after a slash if the next part has no place.
        (
            "Codex",
            27,
            &["  https://a.example/", "  a/1aaaaaaaaaaaaaaaaaaab/", "  c1"],
        ),
        (
            "a margin",
            25,
            &[
                "a     https://a.example/",
                "      a/1aaaaaaaaaaaaaaa",
                "      aaaab/c1",
            ],
        ),
    ] {
        check(name, cols, rows, "a/1aaaaaaaaaaaaaaaaaaab/c1");
    }
}

#[test]
fn whatever_the_next_row_has_is_shown_in_the_question() {
    for (name, upper, lower, path) in [
        ("a word", "https://a.example/ab", "next one", "abnext"),
        ("a setting", "https://a.example/a?", "T=1&b=2", "a?T=1&b=2"),
        ("a part of the host", "abcd https://a.examp", "le/a1", "a1"),
        (
            "an address in it",
            "https://a.example/ab",
            "&u=https://b.example",
            "ab&u=https://b.example",
        ),
    ] {
        check(name, 20, &[upper, lower], path);
    }
}

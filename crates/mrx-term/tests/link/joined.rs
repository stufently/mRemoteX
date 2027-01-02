//! Addresses that a program has broken over several rows, as Claude and Codex draw them.

use super::*;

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
        check(name, cols, rows, "a/1aaaaaaaaaaaaaaaaaaab/c1", None);
    }
}

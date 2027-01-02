//! Rows that look like one address and may be lines of their own.

use super::*;

const JOINED: Option<Doubt> = Some(Doubt::Joined);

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
            JOINED,
        ),
        // Each of these could be a line of its own.
        (
            "a path",
            ["see", "https://a.example/ab", "b/c1"],
            "abb/c1",
            JOINED,
        ),
        (
            "a setting",
            ["see", "https://a.example/ab", "TOKEN=abc123"],
            "abTOKEN=abc123",
            JOINED,
        ),
        (
            "a setting at the end",
            [
                "https://a.example/ab",
                "/aaaaaaaaaaaaaaaaaaa",
                "TOKEN=abc123",
            ],
            "ab/aaaaaaaaaaaaaaaaaaaTOKEN=abc123",
            JOINED,
        ),
        (
            "a long secret",
            [
                "https://a.example/ab",
                "aaaaaaaaaaaaaaaaaaa1",
                "aaaaaaaaaaa1bbb",
            ],
            "abaaaaaaaaaaaaaaaaaaa1aaaaaaaaaaa1bbb",
            JOINED,
        ),
        (
            "a query",
            ["see", "https://a.example/?a", "=b1&c=d"],
            "?a=b1&c=d",
            None,
        ),
        (
            "a query that begins like a setting",
            ["see", "https://a.example/a?", "token=b1&c=d"],
            "a?token=b1&c=d",
            None,
        ),
        (
            "underlined",
            ["see", "\x1b[4mhttps://a.example/ab", "b/c1"],
            "abb/c1",
            None,
        ),
        (
            "a color of its own",
            ["see", "\x1b[34mhttps://a.example/ab", "b/c1\x1b[39m for"],
            "abb/c1",
            None,
        ),
        (
            "all in one color",
            ["see", "\x1b[34mhttps://a.example/ab", "b/c1 for"],
            "abb/c1",
            JOINED,
        ),
    ] {
        let rows = if rows[0] == "see" {
            &rows[1..]
        } else {
            &rows[..]
        };
        check(name, 20, rows, path, doubt);
    }
}

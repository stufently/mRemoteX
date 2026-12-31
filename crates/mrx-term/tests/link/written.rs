//! Links in ordinary text.

use std::time::{Duration, Instant};

use super::*;

/// What the pointer finds over each cell of `part`.
fn over(line: &str, part: &str) -> Vec<Option<String>> {
    let t = term(80, 2, line);
    let start = line[..line.find(part).unwrap()].chars().count();
    let cells = start..start + part.chars().count();
    let mut found: Vec<_> = cells.map(|col| address_at(&t, 0, col as u16)).collect();
    found.dedup();
    found
}

#[test]
fn a_link_ends_where_a_person_would_end_it() {
    let link = "https://example.com/a";
    for line in [
        "see https://example.com/a now",
        "https://example.com/a.",
        "https://example.com/a, and",
        "https://example.com/a?!",
        "(https://example.com/a)",
        "(see https://example.com/a).",
        "https://example.com/a]})).",
        "[a](https://example.com/a)",
        "<https://example.com/a>",
        "'https://example.com/a',b",
        "\"https://example.com/a\",b",
        "url=https://example.com/a",
        "://https://example.com/a",
        "«https://example.com/a»",
    ] {
        assert_eq!(over(line, link), [Some(link.to_owned())], "{line}");
        let t = term(80, 2, line);
        let found = t.link_at(0, line.chars().count() as u16 / 2).unwrap();
        let start = line[..line.find(link).unwrap()].chars().count() as u16;
        let cells = [(0, start, start + link.len() as u16 - 1)];
        assert!(found.cells == cells && is_doubtful(&found, None), "{line}");
    }
    assert_eq!(over("see https://example.com/a. b", ". b"), [None]);
    assert_eq!(over("see https://example.com/a", "see "), [None]);
}

#[test]
fn what_belongs_to_a_link_stays() {
    for link in [
        "https://example.com/a_(b)",
        "https://example.com/a_(b)_c",
        "https://example.com/?u=https://example.org/",
        "https://example.com/a.b,c;d:e",
        "http://[::1]:8080/",
    ] {
        for line in [link.to_owned(), format!("({link}).")] {
            assert_eq!(over(&line, link), [Some(link.to_owned())], "{line}");
        }
    }
}

/// The marks of a letter stay after it, also before the pointer.
#[test]
fn every_cell_of_a_link_gives_the_same_address() {
    let t = term(80, 2, "https://example.com/e\u{301}\u{323}a/b");
    for col in 0..24 {
        let found = address_at(&t, 0, col).unwrap();
        assert_eq!(found, "https://example.com/e%CC%81%CC%A3a/b", "{col}");
    }
}

#[test]
fn a_bad_address_is_no_link_and_no_part_of_it_is() {
    for line in [
        "https://bank.com@evil.com/",
        "file:///C:/Windows/System32/calc.exe",
        "xhttps://example.com/",
        "https://example.com/a'b",
        // Marks without a width are in the cell of the letter before them.
        "https://example.com/a\u{202e}b",
        "https://example.com/a\u{200b}b",
    ] {
        let t = term(80, 2, line);
        for col in 0..80 {
            assert_eq!(address_at(&t, 0, col), None, "{line:?} {col}");
        }
    }
}

#[test]
fn a_link_goes_on_where_the_terminal_wraps() {
    let link = "https://example.com/abcdef";
    let t = term(10, 6, &format!("ab {link} x"));
    for (row, col) in [(0, 3), (0, 9), (1, 0), (2, 8)] {
        let found = t.link_at(row, col).unwrap();
        assert_eq!(found.address.as_str(), link);
        assert!(found.cells == [(0, 3, 9), (1, 0, 9), (2, 0, 8)]);
        assert!(is_doubtful(&found, None));
    }
    assert_eq!(address_at(&t, 2, 9), None);
    // Only what is on the screen is drawn.
    let mut t = term(10, 2, &format!("ab {link}"));
    assert!(t.link_at(0, 0).unwrap().cells == [(0, 0, 9), (1, 0, 8)]);
    t.scroll_lines(1);
    assert!(t.link_at(1, 0).unwrap().cells == [(0, 3, 9), (1, 0, 9)]);
}

#[test]
fn a_link_at_the_edge_may_go_on() {
    let cut = Some(Doubt::MayBeCut);
    for (output, doubt) in [
        ("https://example.com/", cut),
        ("https://example.com/\r\nabc", cut),
        ("https://example.com/ abc", cut),
        // Its last character would not be a part of it.
        ("https://example.com.\r\nevil.org", cut),
        ("https://example.com\r\nabc", None),
        ("https://a.example/漢", cut),
        // The border of a pane, and a text that a program has shortened.
        ("https://a.example│x", cut),
        ("https://a.example…", cut),
        ("https://a.example...", cut),
    ] {
        let found = term(20, 3, output).link_at(0, 9).unwrap();
        assert!(is_doubtful(&found, doubt), "{output:?}");
    }
}

#[test]
fn hidden_text_is_no_link() {
    let t = term(80, 2, "\x1b[8mhttps://example.com/a\x1b[0m");
    assert_eq!(address_at(&t, 0, 9), None);
    let t = term(80, 2, "https://bank.com\x1b[8m.evil.com/\x1b[0m");
    assert_eq!(address_at(&t, 0, 9).unwrap(), "https://bank.com/");
    assert_eq!(address_at(&t, 0, 20), None);
    // Neither half of a wide character is there, on any side of the link.
    let hidden = "\x1b[8m漢\x1b[0m";
    let t = term(80, 2, &format!("{hidden}https://a.example/{hidden}b"));
    assert!(t.link_at(0, 2).unwrap().cells == [(0, 2, 19)]);
    for col in [0, 1, 20, 21, 22] {
        assert_eq!(address_at(&t, 0, col), None, "{col}");
    }
}

#[test]
fn wide_characters_belong_to_the_link() {
    let t = term(80, 2, "https://example.com/漢b");
    let found = t.link_at(0, 21).unwrap();
    assert_eq!(found.address.as_str(), "https://example.com/%E6%BC%A2b");
    assert!(found.cells == [(0, 0, 22)]);
    // It had no place in the first row, and nothing is drawn in the cell that is left.
    let t = term(21, 2, "https://example.com/漢b");
    assert!(t.link_at(0, 0).unwrap().cells == [(0, 0, 19), (1, 0, 2)]);
    assert_eq!(address_at(&t, 0, 20), None);
}

/// An address that is too long is not cut to one that is not.
#[test]
fn nothing_of_a_long_link_is_opened() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default());
    let long = format!(
        "https://example.com/{}",
        "x/https://a.example/".repeat(5_000)
    );
    t.feed(long.as_bytes());
    for scrolled in [0, 600, 10_000] {
        t.scroll_lines(scrolled);
        for col in 0..80 {
            assert_eq!(address_at(&t, 0, col), None);
        }
    }
    // Also in a narrow window, where few letters are in many rows.
    let t = term(2, 300, &format!("https://example.com/{}", "x".repeat(500)));
    assert_eq!(address_at(&t, 0, 0).unwrap().len(), 520);
}

/// The window waits for each search, and the server chooses the text.
#[test]
fn many_brackets_do_not_hold_the_window_up() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default());
    t.feed(format!("https://example.com/{}", ")".repeat(7_000)).as_bytes());
    t.scroll_lines(20);
    let start = Instant::now();
    for col in 0..80 {
        assert_eq!(address_at(&t, 0, col), None);
    }
    // It is well under a second here. With a count for each bracket it is far more.
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_cell_outside_the_screen_has_no_link() {
    let t = term(80, 2, "https://example.com/a");
    assert_eq!(address_at(&t, 2, 0), None);
    assert_eq!(address_at(&t, 0, 80), None);
}

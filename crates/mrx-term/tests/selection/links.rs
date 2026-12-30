//! Double clicks on links.

use super::*;

/// Clicks on every cell of `part` in a line and gives what each click takes.
fn clicks_on(line: &str, part: &str) -> Vec<String> {
    let mut t = term(80, 2, line);
    let start = line.find(part).unwrap();
    let cells = start..start + part.len();
    let mut taken: Vec<_> = cells
        .map(|col| click(&mut t, col as u16, 0, Words).unwrap())
        .collect();
    taken.dedup();
    taken
}

#[test]
fn double_click_takes_a_whole_link() {
    for link in [
        "https://example.com/a?b=c",
        "ssh://admin@example.com",
        "git+ssh://example.com/a.git",
        // The colon before a port and one in a path belong to the link too.
        "http://example.com:8080/a:b",
    ] {
        for line in [link.to_owned(), format!("see <{link}> \"x\" y:z")] {
            assert_eq!(clicks_on(&line, link), [link], "{line}");
        }
    }
}

#[test]
fn a_link_begins_with_its_scheme() {
    let line = "a.txt:12:url=https://example.com/a";
    assert_eq!(clicks_on(line, "https://example.com/a").len(), 1);
    assert_eq!(clicks_on(line, "a.txt"), ["a.txt"]);
    assert_eq!(clicks_on(line, "12"), ["12"]);
    let line = "://https://example.com/a";
    assert_eq!(clicks_on(line, "example"), ["https://example.com/a"]);
    // Neither has a scheme.
    assert_eq!(clicks_on("x ://example.com", "example"), ["//example.com"]);
    assert_eq!(clicks_on("1://example.com", "example"), ["//example.com"]);
}

#[test]
fn a_colon_after_a_link_is_not_a_part_of_it() {
    let line = "https://example.com/a: not found";
    assert_eq!(clicks_on(line, "example"), ["https://example.com/a"]);
    assert_eq!(clicks_on(line, ": not").first().unwrap(), ":");
}

#[test]
fn any_other_colon_separates_words() {
    for (line, part, word) in [
        ("host:22", "host", "host"),
        ("host:22", ":", ":"),
        ("host:22", "22", "22"),
        ("error: x", "error", "error"),
        ("a:/b", "/b", "/b"),
        ("std::fs", "fs", "fs"),
        ("a:/:/b", "/b", "/b"),
    ] {
        assert_eq!(clicks_on(line, part), [word], "{line}");
    }
}

#[test]
fn a_link_goes_on_over_wrapped_lines() {
    let link = "https://a.b/漢c";
    for columns in 5..12 {
        let mut t = term(columns, 6, &format!("x {link} y"));
        // The first cell of every character of the link.
        for (col, row) in [(2, 0), (0, 1), (columns - 1, 0)] {
            assert_eq!(click(&mut t, col, row, Words).unwrap(), link, "{columns}");
        }
    }
}

#[test]
fn dragging_takes_whole_links() {
    let mut t = term(40, 2, "see https://a.b/c now");
    t.select(1, 0, false, Words);
    t.extend_selection(6, 0, false);
    assert_eq!(t.selected_text().unwrap(), "see https://a.b/c");
    t.select(12, 0, false, Words);
    t.extend_selection(1, 0, false);
    assert_eq!(t.selected_text().unwrap(), "see https://a.b/c");
}

/// The scheme is out of reach then, and looking for it would hold the terminal.
#[test]
fn a_link_is_followed_no_further_than_a_word() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default());
    t.feed(format!("http://{}", ":x".repeat(40 * 10_000)).as_bytes());
    t.scroll_lines(5_000);
    assert_eq!(click(&mut t, 0, 10, Words).unwrap().len(), 1);
    t.scroll_lines(20_000);
    let text = click(&mut t, 0, 5, Words).unwrap();
    assert_eq!(text.len(), 80 * 105 + 1, "a hundred rows after the click");
}

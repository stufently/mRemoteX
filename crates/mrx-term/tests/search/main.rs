//! Searching the scrollback and the screen.

mod meanwhile;
mod view;

use mrx_term::SearchDirection::{Newer, Older};
use mrx_term::{
    GridSize, Offers, Progress, Query, SearchDirection, SelectionKind, Step, TerminalModel,
};

const NEEDLE: &str = "needle";

fn term(cols: u16, rows: u16, scrollback: usize, output: &str) -> TerminalModel {
    let mut t = TerminalModel::new(GridSize::new(cols, rows), scrollback, Offers::default());
    t.feed(output.as_bytes());
    t
}

/// To the end, with this output after each part. Gives `wrapped`, or None if nothing was found.
fn search_while(
    t: &mut TerminalModel,
    query: &str,
    direction: SearchDirection,
    output: &str,
) -> Option<bool> {
    let mut query = Query::new(query).unwrap();
    let mut progress = Progress::new(direction);
    for _ in 0..100 {
        match t.search_step(&mut query, progress, &|| true) {
            Step::More(next) => progress = next,
            Step::Match { wrapped } => return Some(wrapped),
            Step::Nothing => return None,
            Step::Unwanted => panic!("it is wanted"),
        }
        t.feed(output.as_bytes());
    }
    panic!("no end");
}

fn search(t: &mut TerminalModel, query: &str, direction: SearchDirection) -> Option<bool> {
    search_while(t, query, direction, "")
}

fn lines(numbers: std::ops::Range<usize>) -> String {
    numbers.map(|line| format!("line {line}\r\n")).collect()
}

/// The marked text of the screen, one part for each run.
fn matched(t: &TerminalModel) -> Vec<String> {
    let lines = t.screen().lines;
    let runs = lines.into_iter().flatten().filter(|run| run.matched);
    runs.map(|run| run.text).collect()
}

#[test]
fn a_query_is_plain_text() {
    let all = r"\.+*?()|[]{}^$#&-~/ ok";
    let narrow = "日".repeat(3000);
    let (before, after) = ("x".repeat(6997), "x".repeat(6997));
    let long = format!("{before}{NEEDLE}{after}");
    // (columns, output, query, what is found)
    for (cols, output, query, found) in [
        (20, "axb a.b", "a.b", Some("a.b")),
        (20, "axb", "a.b", None),
        (20, "x a[b", "a[b", Some("a[b")),
        (40, all, all, Some(all)),
        (20, "Привет", "привет", Some("Привет")),
        (20, "ПРИВЕТ", "привет", Some("ПРИВЕТ")),
        (20, "привет", "Привет", None),
        (5, "hello world", "lo wo", Some("lo wo")),
        (5, "hello\r\nworld", "lowo", None),
        (20, "日本語", "本", Some("本")),
        // The second character does not fit into the first row.
        (4, "a日本", "日本", Some("日本")),
        (4, "a日本", "本", Some("本")),
        // Every row begins with a character that did not fit into the last one.
        (3, &narrow, "zz", None),
        // It lies across the 1000th row, seen from both ends.
        (7, &long, NEEDLE, Some(NEEDLE)),
        (20, "\x1b[8msecret\x1b[0m", "secret", None),
        (20, "\x1b[8ma\x1b[0maa", "aa", Some("aa")),
        (20, "\x1b[8m 日\x1b[0m日 日", " 日", Some(" 日")),
        (20, "aa\x1b[8ma\x1b[0m", "aa", Some("aa")),
    ] {
        for direction in [Older, Newer] {
            let mut t = term(cols, 4, 5000, output);
            let is_there = search(&mut t, query, direction).is_some();
            let selected = t.selected_text().filter(|_| is_there);
            assert_eq!(selected.as_deref(), found, "{output:.30} {query}");
        }
    }
}

#[test]
fn a_query_has_a_length() {
    for (text, is_query) in [
        (String::new(), false),
        ("я".repeat(200), true),
        ("я".repeat(201), false),
    ] {
        assert_eq!(Query::new(&text).is_some(), is_query, "{}", text.len());
    }
}

#[test]
fn every_match_is_visited_once() {
    let output: String = (0..5).map(|n| format!("ab{n} ab{n}\r\n")).collect();
    let mut t = term(20, 3, 100, &output);
    let mut round = |direction| -> Vec<(String, bool)> {
        let next = |_| {
            let wrapped = search(&mut t, "ab", direction).unwrap();
            // The digit after the match says which one it is.
            let screen = t.screen().lines;
            let row = screen
                .into_iter()
                .find(|row| row.iter().any(|run| run.style.selected));
            let row = row.expect("the match is on the screen");
            let selected = row.iter().position(|run| run.style.selected).unwrap();
            let digit = &row[selected + 1].text[..1];
            (format!("{digit} at {}", row[selected].col), wrapped)
        };
        (0..11).map(next).collect()
    };
    let place = |n: usize| format!("{} at {}", n / 2, n % 2 * 4);
    let older: Vec<_> = (0..10).rev().map(|n| (place(n), false)).collect();
    let mut expected = older;
    expected.push((place(9), true));
    assert_eq!(round(Older), expected);
    // On from the last one.
    let newer = std::iter::once((place(0), true));
    let mut expected: Vec<_> = newer.chain((1..10).map(|n| (place(n), false))).collect();
    expected.push((place(0), true));
    assert_eq!(round(Newer), expected);
}

/// A wide character takes a cell more than it has text, and sometimes one at the end of a row.
/// Whatever cell the search begins next to, it finds the one space.
#[test]
fn a_wide_character_has_no_spaces() {
    for (col, row) in (0..5).flat_map(|col| [(col, 0), (col, 1)]) {
        for direction in [Older, Newer] {
            let mut t = term(5, 2, 100, "b 日本本c");
            t.select(col, row, false, SelectionKind::Cells);
            t.extend_selection(col, row, true);
            assert!(search(&mut t, " ", direction).is_some(), "{col} {row}");
            let line = &t.screen().lines[0];
            let selected = line.iter().find(|run| run.style.selected);
            assert_eq!(selected.map(|run| run.col), Some(1), "{col} {row}");
        }
    }
}

#[test]
fn the_other_screen_has_only_what_is_visible() {
    let mut t = term(20, 5, 100, &(NEEDLE.to_owned() + "\r\n" + &lines(0..50)));
    t.feed(b"\x1b[?1049h\x1b[Hwindow");
    assert_eq!(search(&mut t, NEEDLE, Older), None);
    assert!(search(&mut t, "window", Older).is_some());
}

#[test]
fn matches_on_the_screen_are_marked() {
    let mut t = term(5, 4, 100, "");
    t.set_highlight(Query::new("ab"));
    // (output, the marked runs)
    for (output, expected) in [
        ("AB xabab", &["AB", "a", "bab"][..]),
        ("\x1b[8mab\x1b[0m ab", &["ab"]),
        ("a日ab", &["ab"]),
        ("a\r\nb", &[]),
        // The first half of it is above the screen.
        ("    ab\r\n\n\n\r", &["b"]),
    ] {
        t.feed(b"\x1b[2J\x1b[H");
        t.feed(output.as_bytes());
        assert_eq!(matched(&t), expected, "{output:?}");
    }
    t.set_highlight(None);
    assert!(matched(&t).is_empty());
}

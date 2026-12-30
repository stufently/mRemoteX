//! Double and triple clicks.

use super::*;

#[test]
fn double_click_takes_a_word() {
    let mut t = term(12, 3, "ls /var/log (x)\r\n漢字 z");
    assert_eq!(click(&mut t, 5, 0, Words).unwrap(), "/var/log");
    assert_eq!(selected(&t, 0), [3, 4, 5, 6, 7, 8, 9, 10]);
    // The pair of a bracket could be thousands of lines away.
    assert_eq!(click(&mut t, 0, 1, Words).unwrap(), "(");
    assert_eq!(click(&mut t, 3, 2, Words).unwrap(), "漢字");
    assert_eq!(click(&mut t, 9, 2, Words), None, "nothing is there");
}

/// It is drawn as a space and copied as one, whatever it is.
#[test]
fn a_hidden_character_separates_words() {
    // With the column of "bar".
    for (hidden, bar) in [("X", 4), ("漢", 5), ("e\u{301}", 4), (":", 4), (" ", 4)] {
        let mut t = term(20, 2, &format!("foo\x1b[8m{hidden}\x1b[0mbar"));
        for (col, word) in [
            (0, "foo"),
            (2, "foo"),
            (3, " "),
            (bar, "bar"),
            (bar + 2, "bar"),
        ] {
            let text = click(&mut t, col, 0, Words);
            assert_eq!(text.unwrap(), word, "{hidden:?} {col}");
        }
    }
    // The second half of a hidden wide character.
    let mut t = term(20, 2, "foo\x1b[8m漢\x1b[0mbar");
    assert_eq!(click(&mut t, 4, 0, Words).unwrap(), " ");
    // In a link too.
    let mut t = term(40, 2, "https://a.b/\x1b[8mX\x1b[0mc");
    assert_eq!(click(&mut t, 9, 0, Words).unwrap(), "https://a.b/");
    assert_eq!(click(&mut t, 13, 0, Words).unwrap(), "c");
}

/// The empty cell before a wide character that did not fit, moved by DCH.
#[test]
fn a_moved_empty_cell_separates_words() {
    let mut t = term(5, 4, "abcd漢\x1b[1;1H\x1b[2P\x1b[1;4Hx");
    assert_eq!(click(&mut t, 0, 0, Words).unwrap(), "cd");
    assert_eq!(click(&mut t, 2, 0, Words).unwrap(), " ");
    assert_eq!(click(&mut t, 3, 0, Words).unwrap(), "x");
    // The second half of a wide character without the first one.
    let mut t = term(5, 2, "a漢b\x1b[1;2H\x1b[P");
    for (col, word) in [(0, "a"), (1, " "), (2, "b")] {
        assert_eq!(click(&mut t, col, 0, Words).unwrap(), word);
    }
}

#[test]
fn dragging_after_a_double_click_takes_whole_words() {
    let mut t = term(20, 2, "one two three four");
    t.select(5, 0, false, Words);
    let mut to = |col| {
        t.extend_selection(col, 0, false);
        t.selected_text().unwrap()
    };
    assert_eq!(to(9), "two three");
    assert_eq!(to(15), "two three four");
    // The first word stays selected on both sides of it.
    assert_eq!(to(1), "one two");
    assert_eq!(to(5), "two");
    assert_eq!(to(2), "one two");
    assert_eq!(to(10), "two three");
}

#[test]
fn whole_words_survive_new_output() {
    let mut t = term(20, 2, "one two three four");
    t.select(5, 0, false, Words);
    t.extend_selection(1, 0, false);
    t.feed(b"\r\n5\r\n6\r\n7");
    t.scroll_lines(2);
    t.extend_selection(9, 0, false);
    assert_eq!(t.selected_text().unwrap(), "two three");
}

#[test]
fn triple_click_takes_a_line_with_its_wrapped_parts() {
    let mut t = term(10, 5, "0123456789abc\r\nsecond\r\nthird");
    // Without a line end: a shell would run the pasted command at once.
    assert_eq!(click(&mut t, 1, 1, Lines).unwrap(), "0123456789abc");
    assert_eq!(selected(&t, 0).len(), 10);
    t.extend_selection(0, 2, false);
    assert_eq!(t.selected_text().unwrap(), "0123456789abc\nsecond");
    assert_eq!(click(&mut t, 1, 4, Lines), None, "an empty line");
}

/// Looking through all of it would hold the terminal at every movement.
#[test]
fn a_word_that_fills_the_scrollback_is_cut() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default());
    t.feed("x".repeat(80 * 10_024).as_bytes());
    t.scroll_lines(5_000);
    let rows = |text: Option<String>| text.unwrap().len() as f32 / 80.;
    // A hundred rows each way.
    assert_eq!(rows(click(&mut t, 0, 10, Words)), 200. + 1. / 80.);
    t.extend_selection(0, 12, false);
    assert_eq!(rows(t.selected_text()), 202. + 1. / 80.);
    // At the ends of the text.
    t.scroll_lines(10_000);
    assert_eq!(rows(click(&mut t, 79, 0, Words)), 101.);
    t.scroll_lines(-20_000);
    assert_eq!(rows(click(&mut t, 0, 23, Words)), 101.);
}

#[test]
fn a_word_goes_on_over_wrapped_lines() {
    let mut t = term(5, 5, "a bcd漢efgh i\r\nj");
    for (col, row) in [(2, 0), (0, 1), (1, 1), (4, 1), (0, 2)] {
        assert_eq!(click(&mut t, col, row, Words).unwrap(), "bcd漢efgh");
    }
    let mut t = term(5, 5, "abcd漢 i");
    assert_eq!(click(&mut t, 1, 0, Words).unwrap(), "abcd漢");
    assert_eq!(click(&mut t, 1, 1, Words).unwrap(), "abcd漢");
    let mut t = term(5, 5, "abcde\r\nfghij");
    assert_eq!(click(&mut t, 4, 0, Words).unwrap(), "abcde");
    assert_eq!(click(&mut t, 0, 1, Words).unwrap(), "fghij");
}

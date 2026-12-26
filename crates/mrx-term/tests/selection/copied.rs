//! The clipboard gets what the screen shows.

use super::*;

#[test]
fn hidden_text_is_copied_as_the_spaces_that_are_drawn() {
    for (output, text) in [
        ("ls \x1b[8m;rm\x1b[0m x", "ls     x"),
        ("a\x1b[8me\u{301}\x1b[0mb", "a b"),
        ("a\x1b[8m \u{301}\x1b[0mb", "a b"),
        ("a\x1b[8m漢\x1b[0mb", "a b"),
        ("ok\x1b[8msecret", "ok"),
        ("\x1b[8msecret\x1b[0mok", "      ok"),
    ] {
        let mut t = term(20, 2, output);
        assert_eq!(drag(&mut t, (0, 0), (19, 0)).unwrap(), text, "{output:?}");
        assert_eq!(t.screen().line_text(0).trim_end(), text, "{output:?}");
        assert_eq!(click(&mut t, 0, 0, Lines).unwrap(), text, "{output:?}");
    }
    let mut t = term(20, 2, "\x1b[8msecret");
    assert_eq!(drag(&mut t, (0, 0), (19, 0)), None);
    assert_eq!(click(&mut t, 0, 0, Words), None);
}

#[test]
fn hidden_text_leaves_the_rest_as_it_is() {
    let mut t = term(12, 4, "a\tb\x1b[8mc\x1b[0md\r\nnext");
    assert_eq!(drag(&mut t, (0, 0), (11, 1)).unwrap(), "a\tb d\nnext");
    let mut t = term(6, 3, "abc\x1b[8mdefg\x1b[0mh\r\nnext");
    assert_eq!(drag(&mut t, (0, 0), (5, 2)).unwrap(), "abc    h\nnext");
    // From the second half of a hidden wide character.
    let mut t = term(6, 2, "\x1b[8m漢\x1b[0mb");
    assert_eq!(drag(&mut t, (1, 0), (2, 0)).unwrap(), " b");
}

/// DCH moves the empty cell before a wide character to the start of the line.
#[test]
fn a_selection_can_end_at_a_moved_empty_cell() {
    let mut t = term(5, 4, "x\r\nabcd漢\x1b[2;1H\x1b[4P");
    assert_eq!(drag(&mut t, (0, 0), (0, 1)).unwrap(), "x");
    assert_eq!(drag(&mut t, (0, 1), (0, 1)), None);
    let mut t = term(5, 4, "abcd漢\x1b[1;1H\x1b[4P");
    assert_eq!(drag(&mut t, (0, 0), (0, 0)), None);
}

#[test]
fn a_moved_empty_cell_is_copied_as_a_space() {
    let mut t = term(5, 4, "abcd漢\x1b[1;1H\x1b[2P\x1b[1;4Hx");
    assert_eq!(t.screen().line_text(0), "cd x");
    assert_eq!(drag(&mut t, (0, 0), (4, 0)).unwrap(), "cd x");
    assert_eq!(drag(&mut t, (2, 0), (3, 0)).unwrap(), " x");
}

/// DCH can also leave the second half of a wide character alone.
#[test]
fn half_of_a_wide_character_is_a_space() {
    for output in [
        "漢b\x1b[1;1H\x1b[P",
        "a漢b\x1b[1;1H\x1b[2P",
        "a漢b\x1b[1;2H\x1b[P",
    ] {
        let mut t = term(5, 2, output);
        let drawn = t.screen().line_text(0);
        assert_eq!(drag(&mut t, (0, 0), (4, 0)).unwrap(), drawn, "{output:?}");
    }
    let mut t = term(5, 2, "a漢b\x1b[1;2H\x1b[P");
    assert_eq!(drag(&mut t, (1, 0), (2, 0)).unwrap(), " b");
}

/// The lines that a lower window loses are gone, with the selection on them.
#[test]
fn a_new_size_drops_the_selection() {
    for rows in [3, 8] {
        for kind in [Cells, Words, Lines] {
            let mut t = term(10, 5, "1\r\n2\r\n3\r\n4\r\nfive\x1b[H");
            t.select(0, 4, false, kind);
            t.extend_selection(3, 4, true);
            assert_eq!(t.selected_text().unwrap(), "five");
            t.resize(GridSize::new(10, 5));
            assert_eq!(t.selected_text().unwrap(), "five", "the same size");
            t.resize(GridSize::new(10, rows));
            assert_eq!(t.selected_text(), None, "{rows} {kind:?}");
            // The button is still held.
            t.extend_selection(0, 0, true);
            assert_eq!(t.selected_text(), None, "{rows} {kind:?}");
        }
    }
}

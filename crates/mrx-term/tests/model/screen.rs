//! Snapshots and the scrollback.

use super::*;

#[test]
fn scrollback_is_limited() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    for i in 0..1000 {
        t.feed(format!("{i}\r\n").as_bytes());
    }
    assert_eq!(t.history_len(), 100);
}

#[test]
fn scrolling_shows_history_and_hides_the_cursor() {
    let mut t = TerminalModel::new(GridSize::new(80, 3), 100, Offers::default());
    t.feed(b"0\r\n1\r\n2\r\n3\r\n4");
    assert_eq!(t.screen().cursor, Some((1, 2)));
    t.scroll_lines(1);
    let s = t.screen();
    assert_eq!((s.line_text(0), s.cursor), ("1".to_owned(), None));
    t.scroll_lines(i32::MAX);
    assert_eq!(t.screen().line_text(0), "0");
    t.scroll_lines(i32::MIN);
    assert_eq!(t.screen().line_text(0), "2");
}

#[test]
fn region_scroll_keeps_the_view_inside_history() {
    let mut t = TerminalModel::new(GridSize::new(10, 5), 18, Offers::default());
    t.feed(b"top\x1b[2J\x1b[2;3r");
    t.scroll_lines(2);
    t.feed(b"\x1b[S\x1b[S\x1b[S");
    assert_eq!(t.screen().lines.len(), 5);
    t.scroll_lines(-(t.history_len() as i32));
    assert!(t.screen().cursor.is_some());
}

#[test]
fn hidden_cursor_is_not_reported() {
    let mut t = term();
    t.feed(b"ab\x1b[?25l");
    assert_eq!(t.screen().cursor, None);
    t.feed(b"\x1b[?25h");
    assert_eq!(t.screen().cursor, Some((2, 0)));
}

#[test]
fn alternate_screen_restores_text() {
    let mut t = term();
    t.feed(b"before\x1b[?1049h\x1b[2Jvim\x1b[?1049l");
    assert_eq!(t.screen().line_text(0), "before");
}

#[test]
fn unfinished_synchronized_update_is_visible() {
    let mut t = term();
    t.feed(b"\x1b[?2026hlast words");
    assert_eq!(t.screen().line_text(0), "last words");
}

#[test]
fn truecolor_and_inverse() {
    let mut t = term();
    t.feed(b"\x1b[38;2;1;2;3mA\x1b[7mB");
    let s = t.screen();
    assert_eq!(s.lines[0][0].style.fg, Rgb(1, 2, 3));
    assert_eq!(s.lines[0][1].style.bg, Rgb(1, 2, 3));
}

#[test]
fn equal_styles_share_a_run() {
    let mut t = term();
    t.feed(b"ab  c\x1b[1md\x1b[0;3me\x1b[0;4mf");
    let s = t.screen();
    let runs: Vec<_> = s.lines[0]
        .iter()
        .map(|r| (r.col, r.width, r.text.as_str()))
        .collect();
    assert_eq!(
        runs,
        [(0, 5, "ab  c"), (5, 1, "d"), (6, 1, "e"), (7, 1, "f")]
    );
    assert!(s.lines[0][1].style.bold);
    assert!(s.lines[0][2].style.italic);
    assert!(s.lines[0][3].style.underline);
}

#[test]
fn every_attribute_reaches_the_screen() {
    let style = |attributes: &str| {
        let mut t = term();
        t.feed(format!("\x1b[{attributes}mx y \x1b[0m").as_bytes());
        let screen = t.screen();
        assert_eq!(screen.lines[0].len(), 1, "{attributes}");
        let run = &screen.lines[0][0];
        (run.style, run.text.clone())
    };
    let (plain, text) = style("0");
    assert_eq!(text, "x y");
    assert!(!plain.strikethrough && !plain.underline);

    let (struck, text) = style("9");
    assert!(struck.strikethrough);
    assert_eq!(text, "x y ", "the line goes through spaces");
    assert!(!style("9;29").0.strikethrough);
    for underline in ["4", "4:2", "4:3", "4:4", "4:5"] {
        assert!(style(underline).0.underline, "{underline}");
    }
    assert!(style("3").0.italic);
    assert_eq!(style("2").0.fg, Rgb(141, 141, 141));
    let (inverse, _) = style("7");
    assert_eq!((inverse.fg, inverse.bg), (plain.bg, plain.fg));
    assert_eq!(style("8;4").1, "    ");
}

#[test]
fn only_plain_trailing_cells_are_left_out() {
    let mut t = term();
    t.feed(b"a   \r\n\x1b[41m  \x1b[0m  \r\n\x1b[7m \x1b[0m\r\n\x1b[4m \x1b[0m\r\n\x1b[31m ");
    let widths: Vec<u16> = t.screen().lines[..5]
        .iter()
        .map(|line| line.iter().map(|r| r.width).sum())
        .collect();
    assert_eq!(widths, [1, 2, 1, 1, 0]);
}

#[test]
fn wide_char_is_its_own_run() {
    let mut t = term();
    t.feed("a漢b".as_bytes());
    let l = &t.screen().lines[0];
    assert_eq!((l[1].col, l[1].width, l[1].text.as_str()), (1, 2, "漢"));
    assert_eq!(l[2].col, 3);
}

#[test]
fn tabs_and_combining_marks_are_text() {
    let mut t = term();
    t.feed("a\tи\u{306}\x1b[8mhidden".as_bytes());
    assert_eq!(t.screen().line_text(0), "a       и\u{306}");
}

#[test]
fn combining_marks_on_the_screen_are_bounded() {
    let mut t = term();
    t.feed(format!("e{}", "\u{301}".repeat(100)).as_bytes());
    // The letter and 16 marks.
    assert_eq!(t.screen().lines[0][0].text.chars().count(), 17);
}

#[test]
fn line_text_outside_the_screen_is_empty() {
    assert_eq!(term().screen().line_text(24), "");
}

#[test]
fn a_line_is_used_by_text_or_by_the_cursor() {
    let mut t = TerminalModel::new(GridSize::new(10, 3), 100, Offers::default());
    let mut is_used_after = |bytes: &[u8]| {
        t.feed(bytes);
        t.is_line_used()
    };
    assert!(!is_used_after(b""));
    assert!(is_used_after(b"abc"));
    assert!(is_used_after(b"\r"));
    assert!(!is_used_after(b"\r\n"));
    // The end of a long line, which goes on in the next row.
    assert!(is_used_after(b"0123456789ab\r"));
    assert!(!is_used_after(b"\x1b[2K"));
    assert!(is_used_after(b"\x1b[4C"));
}

#[test]
fn scrolling_to_the_bottom_shows_the_newest_lines() {
    let mut t = TerminalModel::new(GridSize::new(10, 2), 100, Offers::default());
    t.feed(b"1\r\n2\r\n3\r\n4");
    t.scroll_lines(2);
    assert_eq!(t.screen().line_text(1), "2");
    t.scroll_to_bottom();
    assert_eq!(t.screen().line_text(1), "4");
}

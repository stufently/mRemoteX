use mrx_term::{GridSize, Rgb, SelectionKind, TerminalModel};

fn term() -> TerminalModel {
    TerminalModel::new(GridSize::new(80, 24), 10_000)
}

#[test]
fn utf8_split_between_chunks() {
    let mut t = term();
    let b = "Привет".as_bytes();
    for x in b {
        t.feed(&[*x]);
    }
    assert_eq!(t.screen().line_text(0), "Привет");
}

#[test]
fn utf8_split_at_any_offset_loses_nothing() {
    let text = "и п: да, 漢 a🙂b";
    for split in 0..=text.len() {
        let mut t = term();
        let (head, tail) = text.as_bytes().split_at(split);
        t.feed(head);
        t.feed(tail);
        assert_eq!(t.screen().line_text(0), text, "split at {split}");
    }
}

#[test]
fn broken_utf8_does_not_swallow_the_next_chunk() {
    let mut t = term();
    t.feed(b"a\xd0");
    t.feed("п\x1b[1mb".as_bytes());
    assert_eq!(t.screen().line_text(0), "a\u{fffd}пb");
}

#[test]
fn tiny_size_is_clamped() {
    let mut t = term();
    t.feed(b"hello");
    t.resize(GridSize::new(0, 0));
    assert_eq!((t.size().cols, t.size().rows), (2, 1));
    t.feed("я漢".as_bytes());
    t.screen();
}

#[test]
fn size_built_without_new_is_clamped() {
    let zero = GridSize { cols: 0, rows: 0 };
    let mut t = TerminalModel::new(zero, 10);
    assert_eq!(t.size(), GridSize::new(2, 1));
    t.resize(GridSize::new(80, 24));
    t.resize(zero);
    assert_eq!(t.size(), GridSize::new(2, 1));
    t.feed("я漢".as_bytes());
    assert_eq!(t.screen().lines.len(), 1);
}

#[test]
fn device_attributes_are_answered() {
    assert!(term().feed(b"\x1b[c").starts_with(b"\x1b[?"));
}

#[test]
fn background_query_is_answered() {
    assert!(term().feed(b"\x1b]11;?\x07").starts_with(b"\x1b]11;rgb:"));
}

#[test]
fn replies_keep_their_order_and_use_changed_colors() {
    let mut t = term();
    assert_eq!(
        t.feed(b"\x1b]11;#010203\x07\x1b[5n\x1b]11;?\x07\x1b[6n"),
        b"\x1b[0n\x1b]11;rgb:0101/0202/0303\x07\x1b[1;1R"
    );
    assert!(t.feed(b"text").is_empty());
}

#[test]
fn every_color_query_is_answered() {
    let mut t = term();
    for index in 0..=255 {
        let reply = t.feed(format!("\x1b]4;{index};?\x07").as_bytes());
        assert!(reply.starts_with(format!("\x1b]4;{index};rgb:").as_bytes()));
    }
    for code in 10..=12 {
        let reply = t.feed(format!("\x1b]{code};?\x07").as_bytes());
        assert!(reply.starts_with(format!("\x1b]{code};rgb:").as_bytes()));
    }
}

#[test]
fn replies_to_one_chunk_are_bounded() {
    let mut t = term();
    let replies = t.feed(&b"\x1b[c".repeat(100_000));
    assert!(replies.len() <= 64 * 1024, "{} bytes", replies.len());
    // Only whole replies are dropped, and the next chunk is answered again.
    assert_eq!(replies.len() % b"\x1b[?6c".len(), 0);
    assert_eq!(t.feed(b"\x1b[c"), b"\x1b[?6c");
}

#[test]
fn one_repeat_is_cut_to_the_screen() {
    for count in [
        "65535",
        "0065535",
        "99999999",
        "65535;1",
        "65535:1",
        "655\x7f35",
    ] {
        let output = format!("a\x1b[{count}b");
        for split in 0..=output.len() {
            let mut t = term();
            t.feed(&output.as_bytes()[..split]);
            t.feed(&output.as_bytes()[split..]);
            assert_eq!(t.screen().line_text(0), "a".repeat(80));
            // Without the limit: 796 lines.
            assert_eq!(t.history_len(), 1, "{count:?} split at {split}");
        }
    }
}

#[test]
fn repeats_in_one_chunk_are_bounded() {
    let mut t = term();
    let hostile = "\x1b[65535b".repeat(8_000);
    t.feed(format!("a{hostile}").as_bytes());
    // 100,000 repeats hold 52 screens of 1,920 cells, with 24 lines each.
    assert_eq!(t.history_len(), 52 * 24 - 23);
    // The next chunk may repeat again. Text after a dropped REP is not lost.
    t.feed(format!("{hostile}\r\nend").as_bytes());
    assert_eq!(t.history_len(), 2 * 52 * 24 - 22);
    assert_eq!(t.screen().line_text(23), "end");
}

#[test]
fn a_chunk_may_fill_a_large_screen_several_times() {
    let mut t = TerminalModel::new(GridSize::new(400, 100), 10_000);
    t.feed(format!("a{}", "\x1b[40000b".repeat(9)).as_bytes());
    // Eight screens of 100 lines, not nine.
    assert_eq!(t.history_len(), 8 * 100 - 99);
}

#[test]
fn title_is_remembered_and_reset() {
    let mut t = term();
    assert_eq!(t.title(), None);
    t.feed("\x1b]0;сервер\x07".as_bytes());
    t.feed(b"text");
    assert_eq!(t.title(), Some("сервер"));
    // Save the unset title, change it, restore.
    let mut t = term();
    t.feed(b"\x1b[22t\x1b]2;vim\x07");
    assert_eq!(t.title(), Some("vim"));
    t.feed(b"\x1b[23t");
    assert_eq!(t.title(), None);
}

#[test]
fn title_is_bounded() {
    let mut t = term();
    t.feed(b"\x1b]2;");
    for _ in 0..100 {
        t.feed("я".repeat(5_000).as_bytes());
    }
    t.feed(b"\x07after");
    let title = t.title().expect("a long title is cut, not dropped");
    assert!(title.starts_with('я') && title.len() <= 4096);
    assert_eq!(t.screen().line_text(0), "after");
}

#[test]
fn long_title_is_cut_at_a_letter() {
    // The limit falls on every byte of a letter in turn.
    for start in ["", "a", "ab", "abc"] {
        for letter in ["я", "漢", "🙂"] {
            let text = format!("{start}{}", letter.repeat(3_000));
            let output = format!("\x1b]2;{text}\x07after");
            let mut whole = term();
            whole.feed(output.as_bytes());
            let mut bytes = term();
            for byte in output.as_bytes() {
                bytes.feed(&[*byte]);
            }
            for t in [whole, bytes] {
                let title = t.title().expect("the title is not empty");
                assert!(text.starts_with(title));
                // With "2;", less than one letter is missing.
                assert!((4091..=4094).contains(&title.len()), "{}", title.len());
                assert_eq!(t.screen().line_text(0), "after");
            }
        }
    }
}

#[test]
fn scrollback_is_limited() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 100);
    for i in 0..1000 {
        t.feed(format!("{i}\r\n").as_bytes());
    }
    assert_eq!(t.history_len(), 100);
}

#[test]
fn scrolling_shows_history_and_hides_the_cursor() {
    let mut t = TerminalModel::new(GridSize::new(80, 3), 100);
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
    let mut t = TerminalModel::new(GridSize::new(10, 5), 18);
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
fn application_cursor_mode_is_reported() {
    let mut t = term();
    assert!(!t.input_mode().app_cursor);
    t.feed(b"\x1b[?1h");
    assert!(t.input_mode().app_cursor);
}

#[test]
fn bracketed_paste_mode_is_reported() {
    let mut t = term();
    t.feed(b"\x1b[?2004h");
    assert!(t.input_mode().bracketed_paste);
}

#[test]
fn oversized_legacy_color_does_not_panic() {
    let mut t = term();
    t.feed(format!("\x1b]11;#{}\x07ok", "0".repeat(51)).as_bytes());
    assert_eq!(t.screen().line_text(0), "ok");
}

#[test]
fn model_can_move_between_threads() {
    fn assert_send<T: Send>() {}
    assert_send::<TerminalModel>();
}

/// Random but repeatable server output, mixed with resizing and scrolling.
#[test]
fn hostile_output_does_not_panic() {
    const PIECES: &[&str] = &[
        "\x1b",
        "\x1b[",
        "\x1b]",
        "\x1b[?",
        "\x1bP",
        "\x07",
        "\x1b\\",
        ";",
        ":",
        "0",
        "1",
        "2",
        "4",
        "9",
        "65535",
        "H",
        "A",
        "B",
        "C",
        "D",
        "J",
        "K",
        "L",
        "M",
        "P",
        "@",
        "X",
        "S",
        "T",
        "b",
        "m",
        "r",
        "t",
        "h",
        "l",
        "I",
        "Z",
        "\x1b7",
        "\x1b8",
        "\x1bM",
        "\x1bc",
        "\x1b#8",
        "\x1b(0",
        "\x1b[?1049h",
        "\x1b[?1049l",
        "\x1b[?6h",
        "\x1b[?7l",
        "\x1b[?7h",
        "\x1b[4h",
        "\x1b[2;3r",
        "\x1b[?2026h",
        "\x1b[?2026l",
        "\x1b[38;5;",
        "\x1b[48;2;",
        "\x1b]4;1;?",
        "\x1b]11;#",
        "\x1b]8;;x",
        "\r",
        "\n",
        "\t",
        "\x08",
        "text",
        "漢",
        "🙂",
        "я",
        "\u{301}",
        "\u{200d}",
        " ",
    ];
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 16) as usize % bound
    };
    for _ in 0..200 {
        let mut t = TerminalModel::new(GridSize::new(next(12) as u16, next(6) as u16), next(20));
        for _ in 0..200 {
            let mut chunk = Vec::new();
            for _ in 0..next(12) {
                match next(8) {
                    0 => chunk.push(next(256) as u8),
                    _ => chunk.extend_from_slice(PIECES[next(PIECES.len())].as_bytes()),
                }
            }
            // Cut the chunk anywhere, also inside a character.
            chunk.truncate(chunk.len().saturating_sub(next(3)));
            t.feed(&chunk);
            match next(6) {
                0 => t.resize(GridSize::new(next(14) as u16, next(8) as u16)),
                1 => t.scroll_lines(next(9) as i32 - 4),
                2 => {
                    let kind = [
                        SelectionKind::Cells,
                        SelectionKind::Words,
                        SelectionKind::Lines,
                    ][next(3)];
                    t.select(next(14) as u16, next(8) as u16, next(2) == 0, kind);
                }
                3 => t.extend_selection(next(14) as u16, next(8) as u16, next(2) == 0),
                _ => {}
            }
            t.selected_text();
            let s = t.screen();
            assert_eq!(s.lines.len(), usize::from(s.size.rows));
            for line in &s.lines {
                let mut col = 0;
                for run in line {
                    assert_eq!(run.col, col);
                    col += run.width;
                }
                assert!(col <= s.size.cols);
            }
            if let Some((col, row)) = s.cursor {
                assert!(col < s.size.cols && row < s.size.rows);
            }
        }
    }
}

//! What a server cannot do: hold the terminal or fill the memory.

use super::*;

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
    let mut t = TerminalModel::new(GridSize::new(400, 100), 10_000, Offers::default());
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
    // What comes after a title that was broken off has no limit.
    for stop in ["\x18", "\x1a"] {
        let mut t = term();
        t.feed(format!("\x1b]2;title{stop}{}after", "\r".repeat(5_000)).as_bytes());
        assert_eq!(t.screen().line_text(0), "after", "{stop:?}");
    }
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

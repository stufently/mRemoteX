mod copied;
mod hostile;
mod limits;
mod messages;
mod program_ends;
mod programs;
mod recorded;
mod replies;
mod screen;

use mrx_term::{GridSize, Offers, Programs, Rgb, SelectionKind, TerminalModel};

fn term() -> TerminalModel {
    TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default())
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
    let mut t = TerminalModel::new(zero, 10, Offers::default());
    assert_eq!(t.size(), GridSize::new(2, 1));
    t.resize(GridSize::new(80, 24));
    t.resize(zero);
    assert_eq!(t.size(), GridSize::new(2, 1));
    t.feed("я漢".as_bytes());
    assert_eq!(t.screen().lines.len(), 1);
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

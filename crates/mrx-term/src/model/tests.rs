mod marks;

use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};

use alacritty_terminal::event::Event;

use super::*;
use crate::stream::Parsed;

fn assert_same(freed: &TerminalModel, bare: &TerminalModel, case: &str) {
    let (a, b) = (freed.term.grid(), bare.term.grid());
    assert_eq!(a.total_lines(), b.total_lines(), "{case}");
    for line in a.topmost_line().0..=a.bottommost_line().0 {
        assert!(a[Line(line)] == b[Line(line)], "{case}: line {line}");
    }
    assert_eq!(a.cursor, b.cursor, "{case}");
    assert_eq!(a.saved_cursor, b.saved_cursor, "{case}");
    assert_eq!(a.display_offset(), b.display_offset(), "{case}");
    assert_eq!(freed.term.mode(), bare.term.mode(), "{case}");
    assert_eq!(freed.term.selection, bare.term.selection, "{case}");
    assert!(freed.screen() == bare.screen(), "{case}");
}

#[test]
fn freeing_memory_after_a_resize_changes_nothing_else() {
    let start = GridSize::new(40, 10);
    let mut text = String::new();
    for i in 0..150 {
        text += &format!("\x1b[3{}m{i} {}漢e\u{301}\r\n", i % 8, "ab ".repeat(i % 40));
    }
    let first = Point::new(Line(2), Column(1));
    // The cursor is in a line that wraps.
    text += &"x".repeat(55);
    let vim = "\x1b[?1049h\x1b[H\x1b[44mvim\x1b[5;7H\x1b7\x1b[3;4Hy";
    for alternate in [false, true] {
        for scroll in [0, 30] {
            for (cols, rows) in [(41, 10), (90, 10), (23, 10), (40, 17), (40, 4), (55, 6)] {
                let case = format!("{alternate} {scroll} {cols}x{rows}");
                let mut models =
                    [(); 2].map(|()| TerminalModel::new(start, 200, Offers::default()));
                for model in &mut models {
                    model.feed(text.as_bytes());
                    model.scroll_lines(scroll);
                    if alternate {
                        model.feed(vim.as_bytes());
                    }
                }
                let [freed, bare] = &mut models;
                for size in [GridSize::new(cols, rows), start] {
                    freed.resize(size);
                    bare.resize(size);
                    // It can be there: the memory is freed some time after the resize.
                    let mut selection = Selection::new(SelectionType::Simple, first, Side::Left);
                    selection.update(Point::new(Line(3), Column(5)), Side::Right);
                    freed.term.selection = Some(selection.clone());
                    bare.term.selection = Some(selection);
                    assert!(freed.free_unused());
                    assert!(!freed.free_unused(), "{case}: only once");
                    assert_same(freed, bare, &case);
                }
                for more in ["\x1b8z\r\n", "\x1b[?1049l", "more\r\nlines\r\n"] {
                    freed.feed(more.as_bytes());
                    bare.feed(more.as_bytes());
                    assert_same(freed, bare, &case);
                }
            }
        }
    }
}

#[test]
fn ordinary_repeats_look_as_the_parser_makes_them() {
    let size = GridSize::new(20, 4);
    let bare = |output: &[u8]| {
        let mut model = TerminalModel::new(size, 100, Offers::default());
        model.parser.advance(&mut model.term, output);
        model.screen()
    };
    // Up to a full line, then a full screen and some unusual ways to write it.
    let mut repeats: Vec<_> = (0..=20).map(|n| format!("\x1b[{n}b")).collect();
    let unusual = [
        "", "80", "007", "7;90", "7:90", ";90", "1\n2", "1\x7f2", "?90", "90 ",
    ];
    repeats.extend(unusual.map(|n| format!("\x1b[{n}b")));
    for repeat in repeats {
        for text in ["a", "漢", "e\u{301}x"] {
            let output = format!("old\r\n12345{text}{repeat}\x1b[31mz").into_bytes();
            let expected = bare(&output);
            for split in 0..=output.len() {
                let mut model = TerminalModel::new(size, 100, Offers::default());
                model.feed(&output[..split]);
                model.feed(&output[split..]);
                let same = model.screen() == expected;
                assert!(same, "{text} {repeat:?} split at {split}");
            }
        }
    }
}

struct Passed(Vec<u8>);

impl Parsed for Passed {
    fn advance(&mut self, piece: &[u8]) {
        self.0.extend_from_slice(piece);
    }

    fn marks(&self) -> usize {
        0
    }

    fn is_alternate(&self) -> bool {
        false
    }

    fn reply(&mut self, _: &'static str) {}
}

#[test]
fn long_way_back_over_tab_stops_is_cut_to_the_line() {
    let size = GridSize::new(20, 2);
    for stops in ["", "\x1b[3g", "\x1b[3g\x1b[6G\x1bH\x1b[13G\x1bH"] {
        for back in [
            "", "0", "1", "2", "19", "20", "21", "65535", "99999;1", "1;99",
        ] {
            let output = format!("{stops}\x1b[18G\x1b[{back}Zx").into_bytes();
            let mut bare = TerminalModel::new(size, 100, Offers::default());
            bare.parser.advance(&mut bare.term, &output);
            for split in 0..=output.len() {
                let mut model = TerminalModel::new(size, 100, Offers::default());
                model.feed(&output[..split]);
                model.feed(&output[split..]);
                let same = model.screen() == bare.screen();
                assert!(same, "{stops:?} {back:?} split at {split}");
            }
        }
    }

    let mut passed = Passed(Vec::new());
    StreamFilter::new(Offers::default()).push(b"\x1b[65535Z\x1b[20Z", (20, 2), &mut passed);
    // The new sequence takes the place of the one that is not finished.
    assert_eq!(passed.0, b"\x1b[65535\x1b[20Z\x1b[20Z");
}

#[test]
fn osc52_emits_no_clipboard_events() {
    let mut model = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    model.feed(b"\x1b]52;c;aGk=\x07");
    model.feed(b"\x1b]52;c;?\x07");
    // Proves that the log works.
    model.feed(b"\x07");

    let events = model.listener.events();
    assert!(events.log.iter().any(|e| matches!(e, Event::Bell)));
    assert!(
        !events
            .log
            .iter()
            .any(|e| matches!(e, Event::ClipboardStore(..) | Event::ClipboardLoad(..)))
    );
}

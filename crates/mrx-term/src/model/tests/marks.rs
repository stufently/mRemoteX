//! Combining marks: they share the cell of the character before them.

use super::*;

fn marks(model: &TerminalModel) -> usize {
    let cells = model.term.grid().display_iter();
    cells
        .filter_map(|cell| cell.zerowidth().map(<[char]>::len))
        .sum()
}

#[test]
fn combining_marks_are_not_repeated() {
    for between in [
        "",
        "\r",
        "\x1b[31m",
        "\x1b[?25h",
        "\x1b[2 q",
        "\x1b[H",
        "\x1b(B",
        "\x1b7",
        "\x1b]2;title\x07",
        "\x1bPtext\x1b\\",
        "\x1b[65535b",
    ] {
        let output = format!("e\u{301}{between}\x1b[50b").into_bytes();
        for split in 0..=output.len() {
            let mut model = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
            model.feed(&output[..split]);
            model.feed(&output[split..]);
            assert_eq!(marks(&model), 1, "{between:?} split at {split}");
        }
    }
}

#[test]
fn combining_marks_in_text_are_kept() {
    let mut model = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    let text = format!("e{0}漢{0}", "\u{301}".repeat(16));
    model.feed(text.as_bytes());
    assert_eq!(marks(&model), 32);
    assert_eq!(model.screen().line_text(0), text);
}

#[test]
fn marks_on_one_cell_are_limited() {
    let output = format!("e{}x", "\u{301}".repeat(1_000_000));
    let mut whole = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    whole.feed(output.as_bytes());
    let mut bytes = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    for byte in output.as_bytes() {
        bytes.feed(&[*byte]);
    }
    for model in [whole, bytes] {
        assert_eq!(marks(&model), 16);
        // What follows is not lost.
        assert!(model.screen().line_text(0).ends_with('x'));
    }
}

/// Whatever the server does between two marks.
#[test]
fn a_cell_does_not_get_more_marks_later() {
    let few = "\u{301}".repeat(10);
    for (text, back) in [
        ("e", "\x1b[31m"),
        ("e", "\x1b[2G"),
        ("e", "\r"),
        ("e", "\x1b[5;5Hx\x1b[H\x1b[C"),
        ("漢", "\x1b[5;5Hx\x1b[H\x1b[2C"),
        ("漢", "\x1b[5;5Hx\x1b[H\x1b[C"),
        // The last column: the next letter would wrap.
        ("\x1b[80Ge", "\x1b7\x1b[Hx\x1b8"),
    ] {
        let mut model = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
        model.feed(text.as_bytes());
        for _ in 0..5 {
            model.feed(few.as_bytes());
            model.feed(back.as_bytes());
        }
        let cells = model.term.grid().display_iter();
        let most = cells.filter_map(|cell| cell.zerowidth().map(<[char]>::len));
        assert_eq!(most.max(), Some(16), "{text:?} {back:?}");
    }
}

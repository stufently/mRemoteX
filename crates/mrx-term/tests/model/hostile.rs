//! Random and broken output.

use super::*;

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
        "\x1b]52;c;",
        "\x1b]7501;",
        "\x1b]7501;?",
        "\x1b]7501;state=idle",
        "\x1b]133;A",
        "\x1b]9;",
        "\x1b]777;notify;",
        "\x1b\\",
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
        let mut t = TerminalModel::new(
            GridSize::new(next(12) as u16, next(6) as u16),
            next(20),
            Offers {
                clipboard: next(2) == 0,
                programs: [Programs::Answer, Programs::Drop, Programs::Ignore][next(3)],
                messages: next(2) == 0,
            },
        );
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

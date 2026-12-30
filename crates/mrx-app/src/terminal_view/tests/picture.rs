//! The last picture of a program whose connection is lost.

use mrx_term::{InputMode, Offers};

use super::*;

fn lines(shared: &SharedTerminal) -> Vec<String> {
    let model = shared.model.lock();
    let (screen, rows) = (model.screen(), model.size().rows);
    let lines = (0..rows).map(|row| screen.line_text(row).trim_end().to_owned());
    lines.filter(|line| !line.is_empty()).collect()
}

/// A program that has drawn three lines and a line of its own in the last row.
fn drawn() -> Arc<SharedTerminal> {
    let shared = SharedTerminal::new(TerminalModel::new(
        GridSize::new(40, 6),
        100,
        Offers::default(),
    ));
    shared.feed(b"before\r\n");
    shared.feed(b"\x1b[?1049h\x1b[?1000;1002;1006;2004;1h\x1b[2;4r\x1b[31m");
    shared.feed(b"\x1b[1;1Hone\x1b[2;1Htwo\x1b[3;1Hthree\x1b[6;1Hstatus\x1b[2;2H");
    shared
}

#[test]
fn a_picture_stays_until_a_session_writes() {
    let shared = drawn();
    shared.keep_picture();
    let history = shared.model.lock().history_len();
    let long = "long ".repeat(20);
    for line in ["lost", long.trim_end(), "not connected", "not connected"] {
        shared.write_line(line);
        let shown = lines(&shared);
        assert_eq!(shown[..3], ["one", "two", "three"], "{line}");
        assert_eq!(shown.len(), 4, "{shown:?}");
        assert!(shown[3].starts_with(&line[..4]), "{shown:?}");
        shared.keep_picture();
        // The next try.
        shared.new_screen();
        shared.feed(b"");
        assert_eq!(lines(&shared), shown);
    }
    let mode = shared.model.lock().input_mode();
    let off = InputMode {
        alternate_scroll: true,
        ..InputMode::default()
    };
    assert_eq!(mode, off);

    shared.feed(b"\x1b[?1049hnew");
    assert_eq!(lines(&shared), ["new"]);
    shared.feed(b"\x1b[?1049l");
    assert_eq!(lines(&shared), Vec::<String>::new());
    // Only the line from before the program.
    let mut model = shared.model.lock();
    assert!(model.history_len() <= history + 1);
    model.scroll_lines(i32::MAX);
    assert_eq!(model.screen().line_text(0).trim_end(), "before");
}

#[test]
fn a_picture_survives_other_sizes_of_the_window() {
    let shared = drawn();
    shared.keep_picture();
    shared.write_line("lost");
    // What a smaller size has cut once does not come back.
    for (cols, rows, cut) in [(40, 9, 0), (30, 4, 0), (50, 12, 0), (40, 3, 1), (40, 6, 1)] {
        shared.resize(GridSize::new(cols, rows));
        assert_eq!(
            lines(&shared),
            ["one", "two", "three", "lost"][cut..],
            "{rows}"
        );
        let screen = shared.model.lock().screen();
        assert_eq!(screen.line_text(rows - 1).trim_end(), "lost", "{rows}");
    }
}

/// A shell has written on the usual screen, or there was no loss.
#[test]
fn nothing_else_is_kept() {
    let shared = drawn();
    shared.write_line("detached");
    assert_eq!(lines(&shared), ["before", "detached"]);
    shared.keep_picture();
    shared.write_line("lost");
    assert_eq!(lines(&shared), ["before", "detached", "lost"]);
}

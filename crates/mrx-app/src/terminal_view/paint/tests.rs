use std::sync::Arc;

use gpui_kit::{TextSystem, WindowTextSystem, px};
use mrx_term::{GridSize, Offers, SelectionKind, TerminalModel};

use super::metrics::{FONT_SIZE, installed_family, text_run};
use super::painter::text_lines;
use super::pieces::{piece_at, pieces};
use super::*;

fn line(text: &str) -> Vec<Run> {
    let mut model = TerminalModel::new(GridSize::new(80, 1), 0, Offers::default());
    model.feed(text.as_bytes());
    model.screen().lines.remove(0)
}

fn columns(line: &[Run]) -> Vec<(u16, u16, &str)> {
    let pieces = line.iter().flat_map(pieces);
    pieces.map(|p| (p.col, p.cols, p.text)).collect()
}

/// The other tests have no real fonts.
#[test]
fn cell_fits_the_installed_font() {
    // Without windows GPUI has no fonts on Windows; on Linux it has them, and
    // there would be no display.
    let headless = !cfg!(windows);
    let platform = gpui_kit::platform::current_platform(headless);
    let text_system = WindowTextSystem::new(Arc::new(TextSystem::new(platform.text_system())));
    let family = installed_family(&text_system);
    assert!(text_system.all_font_names().iter().any(|n| n == family));

    let Metrics { font, cell } = Metrics::new(family, &text_system, 1.0);
    for text in ["iiiiiiiiii", "WWWWWWWWWW", "ЖЖЖЖЖЖЖЖЖЖ", "──────────"]
    {
        let run = text_run(text.len(), font.clone());
        let line = text_system.shape_line(text.into(), FONT_SIZE, &[run], None);
        let difference = f32::from(line.width - cell.width * 10.0).abs();
        assert!(difference < 0.1, "{text}: {:?}, {cell:?}", line.width);
    }
    let height = f32::from(cell.height);
    assert!((14.0..=22.0).contains(&height), "{height}");
}

#[test]
fn a_line_is_clipped_to_its_rows() {
    let terminal = Bounds::new(point(px(16.), px(40.)), size(px(960.), px(680.)));
    let cell = size(px(7.7), px(17.));
    for (row, col) in [(0, 0), (3, 7), (39, 119)] {
        let cell = cell_bounds(terminal.origin, cell, (col, row), 1);
        let line = line_bounds(terminal, cell.top(), cell.size.height);
        assert_eq!((line.top(), line.bottom()), (cell.top(), cell.bottom()));
        assert_eq!((line.left(), line.right()), (px(16.), px(976.)));
    }
}

#[test]
fn lines_of_the_text_are_where_they_belong() {
    let cells = Bounds::new(point(px(16.), px(40.)), size(px(24.), px(20.)));
    let lines = |attributes: &str| -> Vec<_> {
        let run = line(&format!("\x1b[{attributes}ma b")).remove(0);
        text_lines(cells, &run.style).collect()
    };
    assert_eq!(lines("0"), []);
    let at = |y| Bounds::new(point(px(16.), px(y)), size(px(24.), px(1.)));
    assert_eq!(lines("4"), [at(58.)]);
    assert_eq!(lines("9"), [at(51.)]);
    assert_eq!(lines("4;9"), [at(58.), at(51.)]);
}

#[test]
fn selected_text_has_colors_of_its_own() {
    let mut model = TerminalModel::new(GridSize::new(80, 1), 0, Offers::default());
    // Inverse text and text in the color of the background.
    model.feed(b"\x1b[7mab\x1b[0;30;40mcd");
    model.select(1, 0, false, SelectionKind::Cells);
    model.extend_selection(2, 0, true);
    let mut screen = model.screen();
    let before = screen.lines[0].clone();
    highlight(&mut screen);
    let line = &screen.lines[0];
    let texts: Vec<_> = line.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(texts, ["a", "b", "c", "d"]);
    for run in &line[1..3] {
        assert_eq!((run.style.fg, run.style.bg), (SELECTED_FG, SELECTED_BG));
    }
    assert!(line[0] == before[0] && line[3] == before[3]);
}

#[test]
fn ordinary_text_is_one_piece() {
    let line = line("ls Привет é");
    assert_eq!(columns(&line), [(0, 11, "ls Привет é")]);
}

#[test]
fn unusual_characters_do_not_move_the_rest() {
    let line = line("ab漢e\u{301}x→➜yz");
    let expected = [
        (0, 2, "ab"),
        (2, 2, "漢"),
        (4, 1, "e\u{301}"),
        (5, 1, "x"),
        (6, 1, "→"),
        (7, 1, "➜"),
        (8, 2, "yz"),
    ];
    assert_eq!(columns(&line), expected);
}

/// Only the lines are clipped.
#[test]
fn box_drawing_is_apart_from_letters() {
    let line = line("É├──┤Й");
    let pieces: Vec<_> = line.iter().flat_map(pieces).collect();
    let kinds: Vec<_> = pieces.iter().map(|p| (p.col, p.text, p.kind)).collect();
    let expected = [
        (0, "É", Kind::Simple),
        (1, "├──┤", Kind::Lines),
        (5, "Й", Kind::Simple),
    ];
    assert_eq!(kinds, expected);
}

#[test]
fn cursor_on_a_block_is_not_in_its_colors() {
    for block in '\u{2580}'..='\u{259f}' {
        // Ordinary, red on green, inverse and invisible.
        for style in ["0", "31;42", "7", "30;40"] {
            let line = line(&format!("\x1b[{style}m{block}"));
            let under = piece_at(&line, 0);
            let RunStyle { fg, bg, .. } = line[0].style;
            let (cursor, show_text) = cursor_look(under.as_ref());
            assert_eq!(cursor, blocks::cursor_color(fg, bg));
            assert!(![fg, bg, DEFAULT_BG].contains(&cursor), "{block} {style}");
            // It would cover the block cursor.
            assert!(!show_text, "{block} {style}");
        }
    }
}

#[test]
fn cursor_on_a_letter_inverts_it() {
    let line = line("a\x1b[31;42mя─\x1b[32m→");
    let look = |col| cursor_look(piece_at(&line, col).as_ref());
    let red = line[1].style.fg;
    assert_eq!(look(0), (DEFAULT_FG, true));
    assert_eq!(look(1), (red, true));
    assert_eq!(look(2), (red, true));
    // The text has the color of the background.
    assert_eq!(look(3), (DEFAULT_FG, true));
    assert_eq!(look(4), (DEFAULT_FG, true));
}

#[test]
fn equal_blocks_are_one_piece() {
    let line = line("ab███▒▒c░\u{301}");
    let expected = [
        (0, 2, "ab"),
        (2, 3, "███"),
        (5, 2, "▒▒"),
        (7, 1, "c"),
        (8, 1, "░\u{301}"),
    ];
    assert_eq!(columns(&line), expected);
    let under = |col| piece_at(&line, col).map(|(p, _)| (p.col, p.cols, p.text, p.kind));
    assert_eq!(under(3), Some((3, 1, "█", Kind::Block('█'))));
}

#[test]
fn cursor_covers_the_character_under_it() {
    let line = line("aя漢→");
    let at = |col| piece_at(&line, col).map(|(piece, _)| (piece.col, piece.cols, piece.text));
    assert_eq!(at(1), Some((1, 1, "я")));
    assert_eq!(at(2), Some((2, 2, "漢")));
    assert_eq!(at(4), Some((4, 1, "→")));
    assert_eq!(at(5), None);
}

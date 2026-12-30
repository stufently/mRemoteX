mod copied;
mod links;
mod words;

use mrx_term::SelectionKind::{Cells, Lines, Words};
use mrx_term::{GridSize, Offers, SelectionKind, TerminalModel};

fn term(cols: u16, rows: u16, output: &str) -> TerminalModel {
    let mut term = TerminalModel::new(GridSize::new(cols, rows), 100, Offers::default());
    term.feed(output.as_bytes());
    term
}

/// Selects from the left edge of one cell to the right edge of another.
fn drag(term: &mut TerminalModel, from: (u16, u16), to: (u16, u16)) -> Option<String> {
    term.select(from.0, from.1, false, Cells);
    term.extend_selection(to.0, to.1, true);
    term.selected_text()
}

fn click(term: &mut TerminalModel, col: u16, row: u16, kind: SelectionKind) -> Option<String> {
    term.select(col, row, false, kind);
    term.selected_text()
}

/// The columns of a line that are drawn as selected.
fn selected(term: &TerminalModel, row: usize) -> Vec<u16> {
    let screen = term.screen();
    let runs = screen.lines[row].iter().filter(|run| run.style.selected);
    runs.flat_map(|run| run.col..run.col + run.width).collect()
}

#[test]
fn wrapped_line_is_copied_as_one() {
    let mut t = term(10, 4, "0123456789abc\r\nnext");
    let text = drag(&mut t, (0, 0), (2, 1)).unwrap();
    assert_eq!(text, "0123456789abc");
    let text = drag(&mut t, (8, 0), (3, 2)).unwrap();
    assert_eq!(text, "89abc\nnext");
}

#[test]
fn wide_characters_are_copied_whole() {
    let mut t = term(10, 2, "a漢b");
    // Either half, from both sides.
    for (from, to) in [((2, 0), (2, 0)), ((1, 0), (1, 0))] {
        let text = drag(&mut t, from, to).unwrap();
        assert_eq!(text, "漢");
        assert_eq!(selected(&t, 0), [1, 2]);
    }
    t.select(2, 0, true, Cells);
    t.extend_selection(1, 0, false);
    assert_eq!(t.selected_text().unwrap(), "漢");
}

/// The last cell of the line is empty because the character did not fit.
#[test]
fn a_wide_character_on_the_next_line_is_not_copied_by_accident() {
    let mut t = term(5, 3, "abcd漢e");
    assert_eq!(drag(&mut t, (0, 0), (4, 0)).unwrap(), "abcd");
    assert_eq!(drag(&mut t, (0, 0), (1, 1)).unwrap(), "abcd漢");
    assert_eq!(drag(&mut t, (4, 0), (4, 0)), None);
}

#[test]
fn half_of_a_cell_decides() {
    let mut t = term(10, 2, "abcdef");
    let mut text = |from: (u16, bool), to: (u16, bool)| {
        t.select(from.0, 0, from.1, Cells);
        t.extend_selection(to.0, 0, to.1);
        t.selected_text()
    };
    assert_eq!(text((1, false), (3, true)).unwrap(), "bcd");
    assert_eq!(text((1, true), (3, false)).unwrap(), "c");
    assert_eq!(text((3, false), (1, true)).unwrap(), "c");
    assert_eq!(text((1, true), (2, false)), None);
    assert_eq!(text((1, false), (1, false)), None);
}

#[test]
fn a_click_selects_nothing_and_drops_the_old_selection() {
    let mut t = term(10, 2, "abcdef");
    assert!(drag(&mut t, (0, 0), (2, 0)).is_some());
    assert_eq!(click(&mut t, 1, 0, Cells), None);
    assert_eq!(selected(&t, 0), []);

    assert!(drag(&mut t, (0, 0), (2, 0)).is_some());
    t.clear_selection();
    assert_eq!(t.selected_text(), None);
    t.extend_selection(3, 0, true);
    assert_eq!(t.selected_text(), None, "there is nothing to extend");
}

#[test]
fn selection_is_visible_also_without_text() {
    let mut t = term(6, 3, "ab\r\n\r\ncd");
    assert_eq!(drag(&mut t, (1, 0), (0, 2)).unwrap(), "b\n\nc");
    assert_eq!(selected(&t, 0), [1, 2, 3, 4, 5]);
    assert_eq!(selected(&t, 1), [0, 1, 2, 3, 4, 5]);
    assert_eq!(selected(&t, 2), [0]);
    let line: Vec<_> = t.screen().lines[0].iter().map(|run| run.col).collect();
    assert_eq!(line, [0, 1], "other colors begin a new run");
}

#[test]
fn text_in_the_scrollback_is_selected_where_it_is_shown() {
    let mut t = term(10, 2, "0\r\n1\r\n2\r\n3\r\n4");
    t.scroll_lines(2);
    assert_eq!(t.scrolled_lines(), 2);
    assert_eq!(click(&mut t, 0, 0, Lines).unwrap(), "1");
    t.scroll_lines(-2);
    assert_eq!(selected(&t, 0), []);
    assert_eq!(t.selected_text().unwrap(), "1");
    // The wheel turns while the button is held.
    t.extend_selection(0, 0, false);
    assert_eq!(t.selected_text().unwrap(), "1\n2\n3");
}

#[test]
fn selection_survives_output_below_and_dies_with_its_lines() {
    let mut t = TerminalModel::new(GridSize::new(10, 3), 5, Offers::default());
    t.feed(b"keep\r\nme\r\n");
    assert_eq!(drag(&mut t, (0, 0), (1, 1)).unwrap(), "keep\nme");
    for i in 0..4 {
        t.feed(format!("{i}\r\n").as_bytes());
        assert_eq!(t.selected_text().unwrap(), "keep\nme");
    }
    assert_eq!(selected(&t, 0), []);
    t.scroll_lines(i32::MAX);
    assert_eq!(selected(&t, 0).len(), 10);
    t.feed("x\r\n".repeat(20).as_bytes());
    assert_eq!(t.selected_text(), None);
    t.extend_selection(1, 1, true);
    assert_eq!(t.selected_text(), None);
}

#[test]
fn other_columns_and_another_screen_drop_the_selection() {
    for change in ["\x1b[?1049h", "\x1b[2J", "\x1bc"] {
        let mut t = term(10, 3, "text");
        assert!(drag(&mut t, (0, 0), (2, 0)).is_some());
        t.feed(change.as_bytes());
        assert_eq!(t.selected_text(), None, "{change:?}");
    }
    let mut t = term(10, 3, "text");
    assert!(drag(&mut t, (0, 0), (2, 0)).is_some());
    t.resize(GridSize::new(11, 3));
    assert_eq!(t.selected_text(), None);
}

#[test]
fn cells_outside_the_screen_mean_the_nearest_ones() {
    let mut t = term(4, 2, "abcdefgh");
    let text = drag(&mut t, (0, 0), (u16::MAX, u16::MAX));
    assert_eq!(text.unwrap(), "abcdefgh");
}

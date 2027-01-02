//! `Screen`: a snapshot of the visible part for drawing.

mod cells;
mod colors;

use std::ops::Range;

use alacritty_terminal::Term;
use alacritty_terminal::grid::{Row, Scroll};
use alacritty_terminal::index::Line;
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;

use crate::model::{GridSize, TerminalModel};
use crate::search::{Query, marks};
use crate::selection::{selected_columns, selected_range};
use cells::{is_blank, push_text, style};
pub(crate) use cells::{is_wide, shows_space};
pub(crate) use colors::indexed_color;
pub use colors::{DEFAULT_BG, DEFAULT_FG, Rgb};

/// Final look of a cell: inverse, dim and palette colors are already applied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RunStyle {
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
    pub italic: bool,
    /// Every kind of underline.
    pub underline: bool,
    pub strikethrough: bool,
    /// The colors are still the ones without a selection.
    pub selected: bool,
}

/// Neighboring cells of one style. A wide character has `width` 2 and a run of
/// its own.
#[derive(Clone, PartialEq, Eq)]
pub struct Run {
    pub col: u16,
    pub width: u16,
    pub text: String,
    pub style: RunStyle,
    /// It belongs to a match of the search. The colors are still the ones without it.
    pub matched: bool,
}

/// The visible part of the terminal. The runs of a line follow each other from
/// column 0 without gaps; empty cells at the end of a line are left out, unless they
/// are selected.
#[derive(Clone, PartialEq, Eq)]
pub struct Screen {
    pub size: GridSize,
    pub lines: Vec<Vec<Run>>,
    /// (col, row), or `None` when the cursor is hidden or scrolled out of view.
    pub cursor: Option<(u16, u16)>,
}

impl Screen {
    /// Text of a line without trailing spaces.
    pub fn line_text(&self, row: u16) -> String {
        let runs = self.lines.get(usize::from(row));
        let mut text: String = runs
            .into_iter()
            .flatten()
            .map(|run| run.text.as_str())
            .collect();
        text.truncate(text.trim_end_matches(' ').len());
        text
    }
}

impl TerminalModel {
    /// Snapshot of the visible part for drawing.
    pub fn screen(&self) -> Screen {
        let highlight = &mut *self.searching.highlight.borrow_mut();
        let selected = selected_range(&self.term).filter(|_| self.has_selection());
        snapshot(&self.term, self.size(), selected, highlight.as_mut())
    }

    /// The text of the lines that a program writes to now, wherever somebody has scrolled to. Without the
    /// spaces at their ends.
    pub fn live_text(&self) -> String {
        let (grid, colors) = (self.term.grid(), self.term.colors());
        let lines = (0..i32::from(self.size().rows)).map(|row| {
            let runs = line_runs(&grid[Line(row)], colors, 0..0, &[]);
            let text: String = runs.into_iter().map(|run| run.text).collect();
            text.trim_end_matches(' ').to_owned()
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Whether the line of the cursor has something in it, or the cursor is not at its start.
    /// Also while the cursor is hidden or scrolled away.
    pub fn is_line_used(&self) -> bool {
        let grid = self.term.grid();
        let (point, colors) = (grid.cursor.point, self.term.colors());
        let row = &grid[point.line];
        point.column.0 > 0 || row[..].iter().any(|cell| !is_blank(cell, colors))
    }

    /// Shows the newest lines again.
    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }
}

fn snapshot<T>(
    term: &Term<T>,
    size: GridSize,
    selected: Option<SelectionRange>,
    highlight: Option<&mut Query>,
) -> Screen {
    let grid = term.grid();
    let offset = grid.display_offset() as i32;
    let marks = highlight
        .map(|query| marks(term, query))
        .unwrap_or_default();
    let mut marks = marks.chunks(size.cols.into());
    let lines = (0..i32::from(size.rows))
        .map(|row| {
            let line = Line(row - offset);
            let selected = selected_columns(selected.as_ref(), line, size.cols.into());
            let marks = marks.next().unwrap_or_default();
            line_runs(&grid[line], term.colors(), selected, marks)
        })
        .collect();
    Screen {
        size,
        lines,
        cursor: cursor(term, size),
    }
}

fn cursor<T>(term: &Term<T>, size: GridSize) -> Option<(u16, u16)> {
    if !term.mode().contains(TermMode::SHOW_CURSOR) {
        return None;
    }
    let grid = term.grid();
    let point = grid.cursor.point;
    let row = usize::try_from(point.line.0).ok()? + grid.display_offset();
    if row >= usize::from(size.rows) {
        return None;
    }
    let mut col = point.column.0;
    // On the second half of a wide character, point at the character itself.
    if grid[point.line][point.column]
        .flags
        .contains(Flags::WIDE_CHAR_SPACER)
    {
        col = col.saturating_sub(1);
    }
    Some((col as u16, row as u16))
}

/// Up to the last cell that is drawn without a selection.
pub(crate) fn used_columns(cells: &[Cell], colors: &Colors) -> usize {
    let last = cells.iter().rposition(|cell| !is_blank(cell, colors));
    last.map_or(0, |last| last + 1)
}

/// `marks`: which cells belong to a match. Empty: nobody searches.
fn line_runs(row: &Row<Cell>, colors: &Colors, selected: Range<usize>, marks: &[bool]) -> Vec<Run> {
    let cells = &row[..];
    let used = used_columns(cells, colors).max(selected.end);

    let mut runs: Vec<Run> = Vec::new();
    // Whether the next cell may join the last run.
    let mut open = false;
    let mut col = 0;
    while col < used {
        let cell = &cells[col];
        let wide = is_wide(cells, col);
        let mut style = style(cell, colors);
        // Half of a wide character selects all of it.
        style.selected = selected.contains(&col) || wide && selected.contains(&(col + 1));
        let matched = marks.get(col).is_some_and(|marked| *marked);
        let width = if wide { 2 } else { 1 };
        match runs.last_mut() {
            Some(run) if open && !wide && (run.style, run.matched) == (style, matched) => {
                run.width += width;
                push_text(&mut run.text, cell, wide);
            }
            _ => {
                let mut text = String::new();
                push_text(&mut text, cell, wide);
                runs.push(Run {
                    col: col as u16,
                    width,
                    text,
                    style,
                    matched,
                });
            }
        }
        open = !wide;
        col += usize::from(width);
    }
    runs
}

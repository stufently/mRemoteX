//! `Screen`: a snapshot of the visible part for drawing.

mod colors;

use alacritty_terminal::Term;
use alacritty_terminal::grid::Row;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;

use crate::model::GridSize;
pub(crate) use colors::indexed_color;
use colors::resolve;
pub use colors::{DEFAULT_BG, DEFAULT_FG, Rgb};

/// Combining marks drawn per cell. A server can add any number of them to one
/// cell, and the snapshot is built for every frame.
const MAX_COMBINING: usize = 16;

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
}

/// Neighboring cells of one style. A wide character has `width` 2 and a run of
/// its own.
#[derive(Clone, PartialEq, Eq)]
pub struct Run {
    pub col: u16,
    pub width: u16,
    pub text: String,
    pub style: RunStyle,
}

/// The visible part of the terminal. The runs of a line follow each other from
/// column 0 without gaps; empty cells at the end of a line are left out.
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

pub(crate) fn snapshot<T>(term: &Term<T>, size: GridSize) -> Screen {
    let grid = term.grid();
    let offset = grid.display_offset() as i32;
    let lines = (0..i32::from(size.rows))
        .map(|row| line_runs(&grid[Line(row - offset)], term.colors()))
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

fn line_runs(row: &Row<Cell>, colors: &Colors) -> Vec<Run> {
    let cells = &row[..];
    let used = cells
        .iter()
        .rposition(|cell| !is_blank(cell, colors))
        .map_or(0, |last| last + 1);

    let mut runs: Vec<Run> = Vec::new();
    // Whether the next cell may join the last run.
    let mut open = false;
    let mut col = 0;
    while col < used {
        let cell = &cells[col];
        let style = style(cell, colors);
        let wide = is_wide(cells, col);
        let width = if wide { 2 } else { 1 };
        match runs.last_mut() {
            Some(run) if open && !wide && run.style == style => {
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
                });
            }
        }
        open = !wide;
        col += usize::from(width);
    }
    runs
}

/// Both halves must be there: a resize can cut a wide character in two.
fn is_wide(cells: &[Cell], col: usize) -> bool {
    cells[col].flags.contains(Flags::WIDE_CHAR)
        && cells
            .get(col + 1)
            .is_some_and(|next| next.flags.contains(Flags::WIDE_CHAR_SPACER))
}

fn push_text(text: &mut String, cell: &Cell, wide: bool) {
    let c = visible_char(cell);
    if cell.flags.contains(Flags::WIDE_CHAR) && !wide {
        // Half of a wide character has no glyph that fits.
        text.push(' ');
        return;
    }
    text.push(c);
    if !cell.flags.contains(Flags::HIDDEN) {
        text.extend(combining_marks(cell).iter().take(MAX_COMBINING));
    }
}

fn visible_char(cell: &Cell) -> char {
    // The grid keeps the tab character in the cell where a tab started.
    if cell.c == '\t' || cell.flags.contains(Flags::HIDDEN) {
        ' '
    } else {
        cell.c
    }
}

fn combining_marks(cell: &Cell) -> &[char] {
    cell.zerowidth().unwrap_or_default()
}

/// Whether the cell looks the same as one that was never written.
fn is_blank(cell: &Cell, colors: &Colors) -> bool {
    let empty = visible_char(cell) == ' '
        && (combining_marks(cell).is_empty() || cell.flags.contains(Flags::HIDDEN))
        && !cell.flags.contains(Flags::WIDE_CHAR_SPACER);
    if !empty {
        return false;
    }
    let style = style(cell, colors);
    style.bg == DEFAULT_BG && !style.underline && !style.strikethrough
}

fn style(cell: &Cell, colors: &Colors) -> RunStyle {
    let flags = cell.flags;
    let mut fg = resolve(cell.fg, colors);
    let mut bg = resolve(cell.bg, colors);
    if flags.contains(Flags::DIM) {
        fg = fg.dimmed();
    }
    if flags.contains(Flags::INVERSE) {
        std::mem::swap(&mut fg, &mut bg);
    }
    RunStyle {
        fg,
        bg,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underline: flags.intersects(Flags::ALL_UNDERLINES),
        strikethrough: flags.contains(Flags::STRIKEOUT),
    }
}

//! `Screen`: a snapshot of the visible part for drawing.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Row;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use crate::model::GridSize;

/// Text color when the server sets none.
pub const DEFAULT_FG: Rgb = Rgb(0xd4, 0xd4, 0xd4);
/// Background of the terminal. Cells that no `Run` covers have this color.
pub const DEFAULT_BG: Rgb = Rgb(0x1e, 0x1e, 0x1e);

const ANSI_COLORS: [Rgb; 16] = [
    Rgb(0x2b, 0x2b, 0x2b),
    Rgb(0xd1, 0x4d, 0x4d),
    Rgb(0x4e, 0xa8, 0x5a),
    Rgb(0xc9, 0xa2, 0x3a),
    Rgb(0x4a, 0x86, 0xd8),
    Rgb(0xb0, 0x68, 0xc4),
    Rgb(0x3a, 0xa9, 0xb5),
    Rgb(0xcc, 0xcc, 0xcc),
    Rgb(0x7a, 0x7a, 0x7a),
    Rgb(0xf0, 0x71, 0x71),
    Rgb(0x73, 0xd0, 0x80),
    Rgb(0xec, 0xcb, 0x6a),
    Rgb(0x7a, 0xae, 0xf5),
    Rgb(0xd4, 0x90, 0xe6),
    Rgb(0x66, 0xcf, 0xda),
    Rgb(0xf5, 0xf5, 0xf5),
];

/// Combining marks drawn per cell. A server can add any number of them to one
/// cell, and the snapshot is built for every frame.
const MAX_COMBINING: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    fn dimmed(self) -> Self {
        let dim = |channel: u8| (u16::from(channel) * 2 / 3) as u8;
        Self(dim(self.0), dim(self.1), dim(self.2))
    }
}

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

fn resolve(color: Color, colors: &Colors) -> Rgb {
    match color {
        Color::Spec(rgb) => Rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(index) => indexed_color(colors, usize::from(index)),
        Color::Named(name) => indexed_color(colors, name as usize),
    }
}

/// Color by its number in `Colors`: the one set by the server, or our palette.
pub(crate) fn indexed_color(colors: &Colors, index: usize) -> Rgb {
    const DIM_BLACK: usize = NamedColor::DimBlack as usize;
    const DIM_WHITE: usize = NamedColor::DimWhite as usize;
    const BACKGROUND: usize = NamedColor::Background as usize;
    const DIM_FOREGROUND: usize = NamedColor::DimForeground as usize;

    if index < alacritty_terminal::term::color::COUNT
        && let Some(rgb) = colors[index]
    {
        return Rgb(rgb.r, rgb.g, rgb.b);
    }
    match index {
        0..16 => ANSI_COLORS[index],
        16..232 => {
            let level = |step: usize| if step == 0 { 0 } else { (55 + step * 40) as u8 };
            let index = index - 16;
            Rgb(level(index / 36), level(index / 6 % 6), level(index % 6))
        }
        232..=255 => {
            let gray = (8 + (index - 232) * 10) as u8;
            Rgb(gray, gray, gray)
        }
        BACKGROUND => DEFAULT_BG,
        DIM_BLACK..=DIM_WHITE => indexed_color(colors, index - DIM_BLACK).dimmed(),
        DIM_FOREGROUND => DEFAULT_FG.dimmed(),
        // Foreground, bright foreground and cursor.
        _ => DEFAULT_FG,
    }
}

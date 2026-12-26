//! How a cell of the grid looks.

use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;

use super::RunStyle;
use super::colors::{DEFAULT_BG, resolve};

/// Both halves must be there: a resize can cut a wide character in two.
pub(crate) fn is_wide(cells: &[Cell], col: usize) -> bool {
    cells[col].flags.contains(Flags::WIDE_CHAR)
        && cells
            .get(col + 1)
            .is_some_and(|next| next.flags.contains(Flags::WIDE_CHAR_SPACER))
}

/// Whether the screen shows a space and not what the cell has: the text is hidden, the
/// other half of a wide character is missing, or the empty cell before a wide character that
/// did not fit is no longer the last one of its line.
pub(crate) fn shows_space(cells: &[Cell], col: usize) -> bool {
    let cell = &cells[col];
    if cell.flags.contains(Flags::HIDDEN) && (cell.c != ' ' || cell.zerowidth().is_some()) {
        return true;
    }
    if cell.flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
        return col + 1 < cells.len();
    }
    if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
        return col == 0 || !is_wide(cells, col - 1);
    }
    cell.flags.contains(Flags::WIDE_CHAR) && !is_wide(cells, col)
}

pub(super) fn push_text(text: &mut String, cell: &Cell, wide: bool) {
    let c = visible_char(cell);
    if cell.flags.contains(Flags::WIDE_CHAR) && !wide {
        // Half of a wide character has no glyph that fits.
        text.push(' ');
        return;
    }
    text.push(c);
    if !cell.flags.contains(Flags::HIDDEN) {
        text.extend(combining_marks(cell));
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
pub(super) fn is_blank(cell: &Cell, colors: &Colors) -> bool {
    let empty = visible_char(cell) == ' '
        && (combining_marks(cell).is_empty() || cell.flags.contains(Flags::HIDDEN))
        && !cell.flags.contains(Flags::WIDE_CHAR_SPACER);
    if !empty {
        return false;
    }
    let style = style(cell, colors);
    style.bg == DEFAULT_BG && !style.underline && !style.strikethrough
}

pub(super) fn style(cell: &Cell, colors: &Colors) -> RunStyle {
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
        selected: false,
    }
}

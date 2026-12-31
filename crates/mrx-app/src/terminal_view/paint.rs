//! Draws a `Screen`.

mod link;
mod metrics;
mod painter;
mod pieces;

use std::rc::Rc;

use gpui_kit::{
    App, Bounds, ContentMask, Hsla, Pixels, Point, SharedString, Size, Window, fill, point, rgb,
    size,
};
use mrx_term::{DEFAULT_BG, DEFAULT_FG, Rgb, Run, RunStyle, Screen};

use super::blocks;
pub(super) use metrics::{Metrics, font_family};
use painter::Painter;
use pieces::{Kind, Piece};

const SELECTED_FG: Rgb = Rgb(0xff, 0xff, 0xff);
const SELECTED_BG: Rgb = Rgb(0x26, 0x4f, 0x78);
const MATCHED_FG: Rgb = Rgb(0xff, 0xff, 0xff);
const MATCHED_BG: Rgb = Rgb(0x7a, 0x4a, 0x00);

/// What to draw besides the text.
pub(super) struct Overlay {
    pub cursor: Cursor,
    /// Text that the input method is still composing, and its cell.
    pub preedit: Option<(SharedString, (u16, u16))>,
    /// The link under the pointer: rows with their first and last column.
    pub link: Option<Vec<(u16, u16, u16)>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Cursor {
    Block,
    /// The keyboard input goes somewhere else.
    Outline,
}

pub(super) fn screen(
    bounds: Bounds<Pixels>,
    metrics: &Metrics,
    screen: &Rc<Screen>,
    overlay: Overlay,
    window: &mut Window,
    cx: &mut App,
) {
    let painter = Painter { bounds, metrics };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(fill(bounds, color(DEFAULT_BG)));
        // All backgrounds first: a glyph may be wider than its cell.
        for (row, line) in (0..).zip(&screen.lines) {
            for run in line {
                painter.background(row, run, window);
            }
        }
        for (row, line) in (0..).zip(&screen.lines) {
            for run in line {
                painter.run(row, run, window, cx);
            }
        }
        for (row, first, last) in overlay.link.into_iter().flatten() {
            if let Some(line) = screen.lines.get(usize::from(row)) {
                painter.link(row, (first, last), line, window);
            }
        }
        if let Some((col, row)) = screen.cursor {
            let line = screen.lines.get(usize::from(row));
            let line = line.map_or(&[][..], Vec::as_slice);
            painter.cursor(col, row, line, overlay.cursor, window, cx);
        }
        if let Some((text, cell)) = overlay.preedit {
            painter.preedit(text, cell, bounds, window, cx);
        }
    });
}

/// Gives selected text and the matches of a search their colors. They replace the ones of the program:
/// any pair of those could be hard to read on the background of the selection.
pub(super) fn highlight(screen: &mut Screen) {
    for run in screen.lines.iter_mut().flatten() {
        if run.style.selected {
            (run.style.fg, run.style.bg) = (SELECTED_FG, SELECTED_BG);
        } else if run.matched {
            (run.style.fg, run.style.bg) = (MATCHED_FG, MATCHED_BG);
        }
    }
}

/// Bounds of a cell in the window.
pub(super) fn cell_bounds(
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    (col, row): (u16, u16),
    cols: u16,
) -> Bounds<Pixels> {
    let corner = point(cell.width * f32::from(col), cell.height * f32::from(row));
    let width = cell.width * f32::from(cols);
    Bounds::new(origin + corner, size(width, cell.height))
}

/// The whole width: only the height matters.
fn line_bounds(terminal: Bounds<Pixels>, top: Pixels, height: Pixels) -> Bounds<Pixels> {
    let corner = point(terminal.left(), top);
    Bounds::new(corner, size(terminal.size.width, height))
}

/// The color of the cursor, and if the block cursor shows the character under it.
fn cursor_look(under: Option<&(Piece<'_>, &Run)>) -> (Rgb, bool) {
    match under {
        // A block may fill the whole cell and would hide a cursor in its own colors.
        Some((piece, run)) if matches!(piece.kind, Kind::Block(_)) => {
            let RunStyle { fg, bg, .. } = run.style;
            (blocks::cursor_color(fg, bg), false)
        }
        // Inverted colors of the cell are visible on any background.
        Some((_, run)) if run.style.fg != run.style.bg => (run.style.fg, true),
        _ => (DEFAULT_FG, true),
    }
}

fn color(Rgb(r, g, b): Rgb) -> Hsla {
    rgb(u32::from_be_bytes([0, r, g, b])).into()
}

#[cfg(test)]
mod tests;

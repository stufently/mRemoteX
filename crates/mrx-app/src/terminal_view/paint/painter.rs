//! Draws the parts of a screen.

use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, Font, FontStyle, FontWeight, Hsla, Pixels, Point,
    SharedString, TextAlign, TextRun, Window, fill, outline, point, px, size,
};
use mrx_term::{DEFAULT_BG, DEFAULT_FG, Rgb, Run, RunStyle};
use unicode_width::UnicodeWidthChar;

use super::metrics::{FONT_SIZE, Metrics, text_run};
use super::pieces::{Kind, Piece, piece_at, pieces, split};
use super::{Cursor, cell_bounds, color, cursor_look, line_bounds};
use crate::terminal_view::blocks;

pub(super) struct Painter<'a> {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) metrics: &'a Metrics,
}

impl Painter<'_> {
    pub(super) fn cells(&self, col: u16, row: u16, cols: u16) -> Bounds<Pixels> {
        cell_bounds(self.bounds.origin, self.metrics.cell, (col, row), cols)
    }

    pub(super) fn background(&self, row: u16, run: &Run, window: &mut Window) {
        if run.style.bg != DEFAULT_BG {
            let bounds = self.cells(run.col, row, run.width);
            window.paint_quad(fill(bounds, color(run.style.bg)));
        }
    }

    pub(super) fn run(&self, row: u16, run: &Run, window: &mut Window, cx: &mut App) {
        for piece in pieces(run) {
            self.piece(row, &piece, run, run.style.fg, window, cx);
        }
        let cells = self.cells(run.col, row, run.width);
        for line in text_lines(cells, &run.style) {
            window.paint_quad(fill(line, color(run.style.fg)));
        }
    }

    fn piece(
        &self,
        row: u16,
        piece: &Piece<'_>,
        run: &Run,
        fg: Rgb,
        window: &mut Window,
        cx: &mut App,
    ) {
        if piece.text.trim_matches(' ').is_empty() {
            return;
        }
        if let Kind::Block(block) = piece.kind {
            let color = color(fg).opacity(blocks::opacity(block));
            let cell = (piece.col, row);
            let origin = self.bounds.origin;
            let size = self.metrics.cell;
            for part in blocks::rectangles(block, origin, size, cell, piece.cols) {
                window.paint_quad(fill(part, color));
            }
            return;
        }
        let mut font = self.metrics.font.clone();
        if run.style.bold {
            font.weight = FontWeight::BOLD;
        }
        if run.style.italic {
            font.style = FontStyle::Italic;
        }
        let text = SharedString::new(piece.text);
        let origin = self.cells(piece.col, row, 1).origin;
        // One character needs no grid.
        let grid = (piece.kind != Kind::Other).then_some(self.metrics.cell.width);
        // Lines may be higher than the cell to touch each other. They must not cover the
        // text above and below. Letters are not cut: their accents may need the space.
        let clip = (piece.kind == Kind::Lines).then(|| ContentMask {
            bounds: line_bounds(self.bounds, origin.y, self.metrics.cell.height),
        });
        window.with_content_mask(clip, |window| {
            self.text(text, font, color(fg), grid, origin, window, cx);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &self,
        text: SharedString,
        font: Font,
        color: Hsla,
        grid: Option<Pixels>,
        origin: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let run = TextRun {
            color,
            ..text_run(text.len(), font)
        };
        let line = window
            .text_system()
            .shape_line(text, FONT_SIZE, &[run], grid);
        // A glyph that cannot be drawn must not take the window down.
        let _ = line.paint(
            origin,
            self.metrics.cell.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }

    pub(super) fn cursor(
        &self,
        col: u16,
        row: u16,
        line: &[Run],
        cursor: Cursor,
        window: &mut Window,
        cx: &mut App,
    ) {
        let under = piece_at(line, col);
        let cols = under.as_ref().map_or(1, |(piece, _)| piece.cols);
        let bounds = self.cells(col, row, cols);
        let (fill_color, show_text) = cursor_look(under.as_ref());
        match cursor {
            Cursor::Outline => {
                window.paint_quad(outline(bounds, color(fill_color), BorderStyle::Solid));
            }
            Cursor::Block => {
                window.paint_quad(fill(bounds, color(fill_color)));
                if let Some((piece, run)) = under
                    && show_text
                {
                    self.piece(row, &piece, run, run.style.bg, window, cx);
                }
            }
        }
    }

    /// Draws over the text of the line, moved to the left if it does not fit.
    pub(super) fn preedit(
        &self,
        text: SharedString,
        cell: (u16, u16),
        clip: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let cols: usize = text.chars().filter_map(UnicodeWidthChar::width).sum();
        let mut bounds = self.cells(cell.0, cell.1, u16::try_from(cols).unwrap_or(u16::MAX));
        let left = bounds.left().min(clip.right() - bounds.size.width);
        bounds.origin.x = left.max(clip.left());
        window.paint_quad(fill(bounds, color(DEFAULT_BG)));

        let mut col = 0;
        for piece in split(&text) {
            let origin = bounds.origin + point(self.metrics.cell.width * f32::from(col), px(0.));
            let cols = piece
                .chars()
                .filter_map(UnicodeWidthChar::width)
                .sum::<usize>();
            let font = self.metrics.font.clone();
            let piece = SharedString::new(piece);
            self.text(piece, font, color(DEFAULT_FG), None, origin, window, cx);
            col = u16::try_from(cols).unwrap_or(u16::MAX).saturating_add(col);
        }
        window.paint_quad(fill(underline(bounds), color(DEFAULT_FG)));
    }
}

pub(super) fn underline(cells: Bounds<Pixels>) -> Bounds<Pixels> {
    let corner = point(cells.left(), cells.bottom() - px(2.));
    Bounds::new(corner, size(cells.size.width, px(1.)))
}

/// Through the middle of small letters.
fn strikethrough(cells: Bounds<Pixels>) -> Bounds<Pixels> {
    let corner = point(
        cells.left(),
        cells.top() + (cells.size.height * 0.55).round(),
    );
    Bounds::new(corner, size(cells.size.width, px(1.)))
}

/// The lines that belong to the text in these cells. Spaces have them too.
pub(super) fn text_lines(
    cells: Bounds<Pixels>,
    style: &RunStyle,
) -> impl Iterator<Item = Bounds<Pixels>> {
    let under = style.underline.then(|| underline(cells));
    let through = style.strikethrough.then(|| strikethrough(cells));
    under.into_iter().chain(through)
}

//! Draws a `Screen`.

use std::rc::Rc;
use std::sync::OnceLock;

use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, Font, FontFallbacks, FontFeatures, FontStyle,
    FontWeight, Hsla, Pixels, Point, SharedString, Size, TextAlign, TextRun, TextSystem, Window,
    WindowTextSystem, fill, font, outline, point, px, rgb, size,
};
use mrx_term::{DEFAULT_BG, DEFAULT_FG, Rgb, Run, RunStyle, Screen};
use unicode_width::UnicodeWidthChar;

/// The second one is a part of every Windows; the first one is not.
const FONTS: [&str; 2] = ["Cascadia Mono", "Consolas"];
const FONT_SIZE: Pixels = px(14.);

/// Font and cell size.
#[derive(Clone)]
pub(super) struct Metrics {
    font: Font,
    pub cell: Size<Pixels>,
}

impl Metrics {
    pub fn of(window: &Window) -> Self {
        let text_system = window.text_system();
        Self::new(font_family(text_system), text_system, window.scale_factor())
    }

    pub fn new(family: &'static str, text_system: &WindowTextSystem, scale: f32) -> Self {
        let mut font = font(family);
        font.features = FontFeatures::disable_ligatures();
        font.fallbacks = Some(FontFallbacks::from_fonts(vec![FONTS[1].into()]));

        // `ch_width` is the width of the glyph without the space around it.
        let id = text_system.resolve_font(&font);
        let width = text_system.ch_advance(id, FONT_SIZE).unwrap_or_default();
        // The sign of the descent in the font metrics depends on the platform. The
        // metrics of a line are the ones that drawing uses.
        let line =
            text_system.shape_line("0".into(), FONT_SIZE, &[text_run(1, font.clone())], None);
        let height = line.ascent + line.descent;
        Self {
            font,
            cell: size(
                width,
                // Whole device pixels: all lines look the same.
                px((f32::from(height) * scale).ceil() / scale),
            ),
        }
    }
}

fn text_run(len: usize, font: Font) -> TextRun {
    TextRun {
        len,
        font,
        color: color(DEFAULT_FG),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// GPUI replaces a missing family with a proportional font, so this looks at the
/// installed ones.
pub(super) fn font_family(text_system: &TextSystem) -> &'static str {
    static FAMILY: OnceLock<&str> = OnceLock::new();
    FAMILY.get_or_init(|| installed_family(text_system))
}

fn installed_family(text_system: &TextSystem) -> &'static str {
    let installed = text_system.all_font_names();
    let found = FONTS
        .iter()
        .find(|name| installed.iter().any(|i| i == *name));
    found.unwrap_or(&FONTS[1])
}

/// What to draw besides the text.
pub(super) struct Overlay {
    pub cursor: Cursor,
    /// Text that the input method is still composing, and its cell.
    pub preedit: Option<(SharedString, (u16, u16))>,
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
    let painter = Painter {
        origin: bounds.origin,
        metrics,
    };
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

struct Painter<'a> {
    origin: Point<Pixels>,
    metrics: &'a Metrics,
}

impl Painter<'_> {
    fn cells(&self, col: u16, row: u16, cols: u16) -> Bounds<Pixels> {
        cell_bounds(self.origin, self.metrics.cell, (col, row), cols)
    }

    fn background(&self, row: u16, run: &Run, window: &mut Window) {
        if run.style.bg != DEFAULT_BG {
            let bounds = self.cells(run.col, row, run.width);
            window.paint_quad(fill(bounds, color(run.style.bg)));
        }
    }

    fn run(&self, row: u16, run: &Run, window: &mut Window, cx: &mut App) {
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
        let grid = piece.simple.then_some(self.metrics.cell.width);
        self.text(text, font, color(fg), grid, origin, window, cx);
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

    fn cursor(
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
        // Inverted colors of the cell are visible on any background.
        let fill_color = match under {
            Some((_, run)) if run.style.fg != run.style.bg => run.style.fg,
            _ => DEFAULT_FG,
        };
        match cursor {
            Cursor::Outline => {
                window.paint_quad(outline(bounds, color(fill_color), BorderStyle::Solid));
            }
            Cursor::Block => {
                window.paint_quad(fill(bounds, color(fill_color)));
                if let Some((piece, run)) = under {
                    self.piece(row, &piece, run, run.style.bg, window, cx);
                }
            }
        }
    }

    /// Draws over the text of the line, moved to the left if it does not fit.
    fn preedit(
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

fn underline(cells: Bounds<Pixels>) -> Bounds<Pixels> {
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
fn text_lines(cells: Bounds<Pixels>, style: &RunStyle) -> impl Iterator<Item = Bounds<Pixels>> {
    let under = style.underline.then(|| underline(cells));
    let through = style.strikethrough.then(|| strikethrough(cells));
    under.into_iter().chain(through)
}

/// A part of a run that is drawn at its own column.
#[derive(PartialEq, Eq, Debug)]
struct Piece<'a> {
    col: u16,
    cols: u16,
    text: &'a str,
    /// Every character has one cell and a glyph in the terminal font.
    simple: bool,
}

/// Splits a run so that no glyph can move the ones after it: characters that may
/// come from another font, with another width, are drawn one by one.
fn pieces(run: &Run) -> Vec<Piece<'_>> {
    let mut pieces: Vec<Piece<'_>> = Vec::new();
    let mut start = 0;
    for (col, text) in (run.col..).zip(split(&run.text)) {
        let simple = text.chars().all(is_simple);
        match pieces.last_mut() {
            Some(last) if last.simple && simple => {
                last.cols += 1;
                last.text = &run.text[start..][..last.text.len() + text.len()];
            }
            _ => {
                start = text.as_ptr() as usize - run.text.as_ptr() as usize;
                pieces.push(Piece {
                    col,
                    cols: 1,
                    text,
                    simple,
                });
            }
        }
    }
    // A wide character has a run of its own.
    if let [only] = &mut pieces[..]
        && !only.simple
    {
        only.cols = run.width;
    }
    pieces
}

/// Splits text into characters together with their combining marks.
fn split(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let next = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| c.width() != Some(0));
        let (first, tail) = rest.split_at(next.map_or(rest.len(), |(index, _)| index));
        rest = tail;
        (!first.is_empty()).then_some(first)
    })
}

/// Latin, Greek, Cyrillic, box drawing and blocks: both terminal fonts have them.
fn is_simple(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{17f}'
        | '\u{391}'..='\u{3c9}' | '\u{401}'..='\u{45f}' | '\u{2500}'..='\u{2593}')
}

fn piece_at(line: &[Run], col: u16) -> Option<(Piece<'_>, &Run)> {
    let run = line
        .iter()
        .find(|run| (run.col..run.col + run.width).contains(&col))?;
    let mut piece = pieces(run)
        .into_iter()
        .find(|piece| (piece.col..piece.col + piece.cols).contains(&col))?;
    if piece.simple {
        let index = usize::from(col - piece.col);
        piece.text = split(piece.text).nth(index)?;
        piece.col = col;
        piece.cols = 1;
    }
    Some((piece, run))
}

fn color(Rgb(r, g, b): Rgb) -> Hsla {
    rgb(u32::from_be_bytes([0, r, g, b])).into()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mrx_term::{GridSize, TerminalModel};

    use super::*;

    fn line(text: &str) -> Vec<Run> {
        let mut model = TerminalModel::new(GridSize::new(80, 1), 0);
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
    fn ordinary_text_is_one_piece() {
        let line = line("ls Привет ├──┤ é");
        assert_eq!(columns(&line), [(0, 16, "ls Привет ├──┤ é")]);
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

    #[test]
    fn cursor_covers_the_character_under_it() {
        let line = line("aя漢→");
        let at = |col| piece_at(&line, col).map(|(piece, _)| (piece.col, piece.cols, piece.text));
        assert_eq!(at(1), Some((1, 1, "я")));
        assert_eq!(at(2), Some((2, 2, "漢")));
        assert_eq!(at(4), Some((4, 1, "→")));
        assert_eq!(at(5), None);
    }
}

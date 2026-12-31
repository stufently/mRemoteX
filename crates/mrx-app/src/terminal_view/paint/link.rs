//! Draws the link under the pointer.

use gpui_kit::{Window, fill};
use mrx_term::Run;

use super::color;
use super::painter::{Painter, underline};

impl Painter<'_> {
    /// A line under these cells, in the color of their text.
    pub(super) fn link(
        &self,
        row: u16,
        (first, last): (u16, u16),
        line: &[Run],
        window: &mut Window,
    ) {
        for run in line {
            let start = run.col.max(first);
            let end = (run.col + run.width).min(last + 1);
            if start < end {
                let cells = self.cells(start, row, end - start);
                window.paint_quad(fill(underline(cells), color(run.style.fg)));
            }
        }
    }
}

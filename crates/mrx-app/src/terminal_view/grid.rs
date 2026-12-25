//! How many cells fit into an area.

use gpui_kit::{Pixels, Size, Window};
use mrx_term::GridSize;

use super::paint::Metrics;

/// Number of whole cells that fit into the area.
pub fn grid_size(width: f32, height: f32, cell_w: f32, cell_h: f32) -> GridSize {
    let count = |length: f32, cell: f32| {
        let count = length / cell;
        // The cast rounds down and limits the number to the range of `u16`.
        if count.is_finite() { count as u16 } else { 0 }
    };
    GridSize::new(count(width, cell_w), count(height, cell_h))
}

/// `None` if the font could not be measured.
pub(super) fn fitting_grid(area: Size<Pixels>, cell: Size<Pixels>) -> Option<GridSize> {
    let (width, height) = (f32::from(cell.width), f32::from(cell.height));
    let good = |side: f32| side.is_normal() && side > 0.;
    (good(width) && good(height))
        .then(|| grid_size(area.width.into(), area.height.into(), width, height))
}

/// The grid that a terminal in this area is going to have.
pub fn future_grid(area: Size<Pixels>, window: &Window) -> Option<GridSize> {
    fitting_grid(area, Metrics::of(window).cell)
}

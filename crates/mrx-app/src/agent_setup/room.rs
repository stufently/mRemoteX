//! How much of the window its two lists get.

use gpui_kit::{Pixels, Window, px};

use crate::lines::{MOST_ROWS, ROW};

/// Of the height of the window, for the agents and the changes: the buttons under them stay on the
/// screen, and the changes stay next to the buttons.
const MOST_HEIGHT: f32 = 0.6;
/// Of that height, for the changes at most.
const CHANGES: f32 = 0.5;
/// In rem: their label and what is around the lines.
const AROUND_LINES: f32 = 2.75;
/// In rem: what the program says over the buttons, in two lines.
const NOTICE: f32 = 3.25;
const FEWEST_ROWS: usize = 3;

/// How high the agents and the changes are together, and how many rows the changes have.
pub fn room(window: &Window, has_notice: bool) -> (Pixels, usize) {
    let rem = window.rem_size();
    let notice = if has_notice { rem * NOTICE } else { px(0.) };
    let room = window.viewport_size().height * MOST_HEIGHT - notice;
    let rows = ((room * CHANGES - rem * AROUND_LINES) / (rem * ROW)).floor() as usize;
    (room, rows.clamp(FEWEST_ROWS, MOST_ROWS))
}

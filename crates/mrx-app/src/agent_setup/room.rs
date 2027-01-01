//! How much of the window its two lists get.

use gpui_kit::component::{ActiveTheme as _, window_paddings};
use gpui_kit::{App, Pixels, Window, px};

use crate::lines::{MOST_ROWS, ROW};

/// Of a dialog of the kit, above its content and below. Both count: without the border the content
/// would be higher than its place, and the whole dialog would scroll.
const PADDING: Pixels = px(16.);
const BORDER: Pixels = px(1.);
/// In rem: the title and the buttons, with the gaps. The rest is for the agents and the changes, so
/// the buttons under them stay on the screen, and the changes stay next to the buttons.
const TITLE_AND_BUTTONS: f32 = 4.5;
/// Of that height, for the changes at most.
const CHANGES: f32 = 0.5;
/// In rem: their label and what is around the lines.
const AROUND_LINES: f32 = 2.75;
/// In rem: what the program says over the buttons, in two lines.
const NOTICE: f32 = 3.25;
const FEWEST_ROWS: usize = 3;
/// In rem: in a lower window the first agent would not be in view under the explanation.
const LOW: f32 = 35.;

pub struct Room {
    /// Of the agents and the changes together.
    pub height: Pixels,
    /// Of the changes.
    pub most_rows: usize,
    pub is_low: bool,
}

pub fn room(window: &Window, has_notice: bool, cx: &App) -> Room {
    let rem = window.rem_size();
    let notice = if has_notice { rem * NOTICE } else { px(0.) };
    let all = window.viewport_size().height;
    // What the kit keeps free around the dialog, in the window without its shadow.
    let (shadow, margin) = (window_paddings(window), cx.theme().spacing_tokens().lg);
    let edges = shadow.top + shadow.bottom + (margin + BORDER + PADDING) * 2.;
    let height = (all - edges - rem * TITLE_AND_BUTTONS - notice).max(px(0.));
    let rows = ((height * CHANGES - rem * AROUND_LINES) / (rem * ROW)).floor() as usize;
    Room {
        height,
        most_rows: rows.clamp(FEWEST_ROWS, MOST_ROWS),
        is_low: all < rem * LOW,
    }
}

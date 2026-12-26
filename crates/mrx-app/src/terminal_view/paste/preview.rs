//! What the question about a paste shows of it.

use crate::visible::visible;

pub(super) const PREVIEW_LINES: usize = 5;
pub(super) const PREVIEW_CHARS: usize = 60;

/// The start of the text, small enough for the dialog.
pub(super) fn preview(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    let mut preview: Vec<_> = lines.by_ref().take(PREVIEW_LINES).map(shorten).collect();
    if lines.next().is_some() {
        preview.push("…".into());
    }
    preview
}

fn shorten(line: &str) -> String {
    let mut chars = line.chars();
    let mut short: String = chars.by_ref().take(PREVIEW_CHARS).map(visible).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

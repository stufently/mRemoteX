//! What the question about a paste shows of it.

use crate::visible::short_text;

pub(super) const PREVIEW_LINES: usize = 5;

/// The start of the text, small enough for the dialog.
pub(super) fn preview(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    let mut preview: Vec<_> = lines.by_ref().take(PREVIEW_LINES).map(short_text).collect();
    if lines.next().is_some() {
        preview.push("…".into());
    }
    preview
}

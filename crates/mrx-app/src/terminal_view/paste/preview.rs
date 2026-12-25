//! What the question about a paste shows of it.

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

/// Nothing in the preview may hide or reorder the text around it.
fn visible(c: char) -> char {
    match c {
        '\t' => ' ',
        '\u{ad}' | '\u{61c}' | '\u{feff}' => '\u{fffd}',
        '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => '\u{fffd}',
        // Tags: copies of ASCII that nobody sees.
        '\u{e0000}'..='\u{e007f}' => '\u{fffd}',
        c if c.is_control() => '\u{fffd}',
        c => c,
    }
}

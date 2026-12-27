//! Text from outside on the screen.

pub use mrx_ssh::visible;

/// How much of a text `short_text` shows, without the "…".
pub const SHORT_CHARS: usize = 60;

/// For names, addresses, paths and anything else that comes from a file or a person.
pub fn visible_text(text: &str) -> String {
    text.chars().map(visible).collect()
}

/// The start of the text, also safe to show, where several stand in one line or a dialog has
/// little space.
pub fn short_text(text: &str) -> String {
    let mut chars = text.chars();
    let mut short: String = chars.by_ref().take(SHORT_CHARS).map(visible).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

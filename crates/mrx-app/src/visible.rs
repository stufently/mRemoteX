//! Text from outside on the screen.

pub use mrx_ssh::visible;

/// For names, addresses, paths and anything else that comes from a file or a person.
pub fn visible_text(text: &str) -> String {
    text.chars().map(visible).collect()
}

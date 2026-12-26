//! Text from outside on the screen.

/// Nothing in a shown text may hide or reorder what is around it.
pub fn visible(c: char) -> char {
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

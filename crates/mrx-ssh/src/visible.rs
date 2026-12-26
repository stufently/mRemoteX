//! Text from outside, made safe to show.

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

/// The first `max` characters for a text on one line: a line break and any other control
/// character is a space.
pub(crate) fn printable(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { visible(c) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_the_server_is_short_and_hides_nothing() {
        assert_eq!(printable("a\x1b[2J\r\nb\u{9b}c", 300), "a [2J  b c");
        assert_eq!(
            printable("1\u{202e}2\u{2066}3\u{200b}4\u{ad}5\u{e0041}", 300),
            "1\u{fffd}2\u{fffd}3\u{fffd}4\u{fffd}5\u{fffd}"
        );
        assert_eq!(printable("Пароль: ", 300), "Пароль: ");
        // Letters and not bytes.
        assert_eq!(printable(&"ж".repeat(1000), 500), "ж".repeat(500));
    }
}

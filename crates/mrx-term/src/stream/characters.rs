//! Characters in raw UTF-8.

use unicode_width::UnicodeWidthChar;

/// Length of an unfinished but so far valid character at the end of `bytes`.
pub(super) fn partial_suffix_len(bytes: &[u8]) -> usize {
    for len in 1..=bytes.len().min(3) {
        let suffix = &bytes[bytes.len() - len..];
        // Go back over continuation bytes to the byte that starts the character.
        if suffix[0] & 0b1100_0000 == 0b1000_0000 {
            continue;
        }
        return match std::str::from_utf8(suffix) {
            Err(error) if error.valid_up_to() == 0 && error.error_len().is_none() => len,
            _ => 0,
        };
    }
    0
}

/// How many bytes a character has that begins with this byte. 1 for all others.
pub(super) fn len(first: u8) -> usize {
    match first {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    }
}

/// Length of the character at the start of `bytes` if it is a mark, which goes into the
/// cell of the character before it.
pub(super) fn mark_len(bytes: &[u8]) -> Option<usize> {
    let bytes = bytes.get(..len(*bytes.first()?))?;
    let mark = std::str::from_utf8(bytes).ok()?.chars().next()?;
    (mark.width() == Some(0)).then_some(bytes.len())
}

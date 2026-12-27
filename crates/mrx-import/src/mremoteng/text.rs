//! From the bytes of the file to text.

use std::borrow::Cow;

use super::OpenError;

pub(super) const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;

pub(super) fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, OpenError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(OpenError::TooBig);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return from_utf16(rest, u16::from_le_bytes).map(Cow::Owned);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return from_utf16(rest, u16::from_be_bytes).map(Cow::Owned);
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match str::from_utf8(bytes) {
        Ok(text) => Ok(Cow::Borrowed(text)),
        Err(error) => {
            let good = String::from_utf8_lossy(&bytes[..error.valid_up_to()]);
            Err(damaged_after(&good))
        }
    }
}

fn from_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, OpenError> {
    let (pairs, odd) = bytes.as_chunks::<2>();
    let mut text = String::with_capacity(pairs.len());
    for letter in char::decode_utf16(pairs.iter().map(|&pair| unit(pair))) {
        let Ok(letter) = letter else {
            return Err(damaged_after(&text));
        };
        text.push(letter);
        // It takes up to three bytes for two.
        if text.len() > MAX_FILE_BYTES {
            return Err(OpenError::TooBig);
        }
    }
    if odd.is_empty() {
        Ok(text)
    } else {
        Err(damaged_after(&text))
    }
}

/// The place where this text ends.
pub(super) fn damaged_after(text: &str) -> OpenError {
    let last_line = text.rsplit('\n').next().unwrap_or_default();
    let number = |count: usize| u32::try_from(count + 1).unwrap_or(u32::MAX);
    OpenError::Damaged {
        line: number(text.matches('\n').count()),
        column: number(last_line.chars().count()),
    }
}

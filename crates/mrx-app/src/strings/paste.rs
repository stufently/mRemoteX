//! Questions before a paste.

use super::mb;

pub const PASTE: &str = "Paste";
pub const PASTE_WARNING: &str = "The program in the terminal may run these lines at once.";
pub const LARGE_PASTE_WARNING: &str = "Sending this much text can take a while.";
pub const PASTE_TOO_LARGE: &str = "Too much text to paste";
pub const PASTE_TOO_LARGE_ADVICE: &str =
    "The clipboard has more than 16 MB of text. Copy it to the server as a file.";

pub fn paste_title(lines: usize) -> String {
    match lines {
        1 => "Paste a line that ends with Enter?".into(),
        _ => format!("Paste {lines} lines?"),
    }
}

pub fn large_paste_title(bytes: u64) -> String {
    format!("Paste {}?", mb(bytes))
}

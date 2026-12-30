//! An error of Windows for the journal and the result.

use std::fmt::{self, Display, Formatter};

use crate::strings;

const LONGEST: usize = 200;

/// The only form in which the text of an error gets there. It names no file and no folder: a path
/// could name the user.
#[derive(Debug, PartialEq, Eq)]
pub struct Problem(String);

impl Problem {
    pub fn new(error: impl Display) -> Self {
        let text = error.to_string();
        if text.contains(['\\', '/']) {
            return Self(strings::problem_with_path(code(&text)));
        }
        let line = text.replace(['\r', '\n'], " ");
        let mut short: String = line.chars().take(LONGEST).collect();
        // It stands at the end, which can be cut off.
        if let Some(code) = code(&line)
            && !short.contains(code)
        {
            short.push_str(&format!(" ({code})"));
        }
        Self(short)
    }
}

impl Display for Problem {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The number of the error, as Windows writes it at the end: `0x80070005`.
fn code(text: &str) -> Option<&str> {
    let code = text.get(text.rfind("0x")?..)?.get(..10)?;
    let is_number = code[2..].bytes().all(|digit| digit.is_ascii_hexdigit());
    is_number.then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_never_brings_a_path() {
        let left_out = "an error with the name of a file, which is left out";
        for (text, expected) in [
            (
                "Access is denied. (0x80070005)",
                "Access is denied. (0x80070005)",
            ),
            ("cannot read C:\\Users\\somebody\\x", left_out),
            ("cannot read C:/Users/somebody/0xsomebody", left_out),
            (
                "cannot read C:\\Users\\somebody\\x (0x80070005)",
                &format!("{left_out} (0x80070005)"),
            ),
            ("two\r\nlines", "two  lines"),
            (&"я".repeat(1000), &"я".repeat(LONGEST)),
            (
                &format!("{} (0x80070005)", "я".repeat(1000)),
                &format!("{} (0x80070005)", "я".repeat(LONGEST)),
            ),
        ] {
            assert_eq!(Problem::new(text).to_string(), expected);
        }
    }
}

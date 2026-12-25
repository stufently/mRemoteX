//! Keys and pasted text as the bytes a terminal sends.

use crate::model::InputMode;

/// A pressed key. There is no `Debug`: the key can be a part of a password.
#[derive(Clone, Copy)]
pub struct KeyPress<'a> {
    /// Name of the key without the layout: "c", "enter", "up", "f5".
    pub key: &'a str,
    /// The text this key types.
    pub key_char: Option<&'a str>,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Bytes for a key. `None` means the key sends nothing by itself: ordinary text
/// arrives through text input (IME).
pub fn encode_key(key: &KeyPress<'_>, mode: InputMode) -> Option<Vec<u8>> {
    // AltGr looks like Ctrl+Alt. If the key types something, it is text.
    if key.ctrl && key.alt && key.key_char.is_some() {
        return None;
    }
    encode_special(key, mode)
        .or_else(|| encode_simple(key))
        .or_else(|| encode_character(key))
}

/// Pasted text as terminal input. Line ends become `\r`. Control characters are
/// removed, except tabs: the text must neither end a bracketed paste nor act as
/// key presses such as Ctrl+C.
pub fn encode_paste(text: &str, mode: InputMode) -> Vec<u8> {
    let mut text = text.replace("\r\n", "\r").replace('\n', "\r");
    text.retain(|c| !c.is_control() || matches!(c, '\r' | '\t'));
    if mode.bracketed_paste {
        text = format!("\x1b[200~{text}\x1b[201~");
    }
    text.into_bytes()
}

/// Whether the shell could run a part of the pasted text at once: it has a line
/// end, and the program did not turn on bracketed paste.
pub fn paste_needs_confirmation(text: &str, mode: InputMode) -> bool {
    !mode.bracketed_paste && text.contains(['\r', '\n'])
}

/// Keys that xterm sends as escape sequences.
enum Special {
    /// `CSI letter`, or `SS3 letter` in application cursor mode.
    Cursor(char),
    /// `SS3 letter`: F1 to F4.
    Function(char),
    /// `CSI number ~`.
    Number(u8),
}

fn encode_special(key: &KeyPress<'_>, mode: InputMode) -> Option<Vec<u8>> {
    let special = match key.key {
        "up" => Special::Cursor('A'),
        "down" => Special::Cursor('B'),
        "right" => Special::Cursor('C'),
        "left" => Special::Cursor('D'),
        "end" => Special::Cursor('F'),
        "home" => Special::Cursor('H'),
        "f1" => Special::Function('P'),
        "f2" => Special::Function('Q'),
        "f3" => Special::Function('R'),
        "f4" => Special::Function('S'),
        "insert" => Special::Number(2),
        "delete" => Special::Number(3),
        "pageup" => Special::Number(5),
        "pagedown" => Special::Number(6),
        "f5" => Special::Number(15),
        "f6" => Special::Number(17),
        "f7" => Special::Number(18),
        "f8" => Special::Number(19),
        "f9" => Special::Number(20),
        "f10" => Special::Number(21),
        "f11" => Special::Number(23),
        "f12" => Special::Number(24),
        _ => return None,
    };
    let modifier = 1 + u8::from(key.shift) + 2 * u8::from(key.alt) + 4 * u8::from(key.ctrl);
    let sequence = match (special, modifier) {
        (Special::Cursor(letter), 1) if !mode.app_cursor => format!("\x1b[{letter}"),
        (Special::Cursor(letter) | Special::Function(letter), 1) => format!("\x1bO{letter}"),
        (Special::Cursor(letter) | Special::Function(letter), _) => {
            format!("\x1b[1;{modifier}{letter}")
        }
        (Special::Number(number), 1) => format!("\x1b[{number}~"),
        (Special::Number(number), _) => format!("\x1b[{number};{modifier}~"),
    };
    Some(sequence.into_bytes())
}

/// Keys that have a control character of their own.
fn encode_simple(key: &KeyPress<'_>) -> Option<Vec<u8>> {
    let bytes: &[u8] = match key.key {
        "enter" => b"\r",
        "tab" if key.shift => b"\x1b[Z",
        "tab" => b"\t",
        "backspace" if key.ctrl => b"\x08",
        "backspace" => b"\x7f",
        "escape" => b"\x1b",
        _ => return None,
    };
    Some(with_alt(key.alt, bytes))
}

/// Ctrl or Alt with a character key. Uses the key and not the typed text: in a
/// Russian layout the C key types "с", and Ctrl+C must still work.
fn encode_character(key: &KeyPress<'_>) -> Option<Vec<u8>> {
    if !key.ctrl && !key.alt {
        return None;
    }
    let name = if key.key == "space" { " " } else { key.key };
    let mut chars = name.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    if key.ctrl {
        // Copy and paste belong to the application. Without this, Ctrl+Shift+C
        // would interrupt the running program.
        if key.shift && matches!(c, 'c' | 'v') {
            return None;
        }
        // AltGr looks like Ctrl+Alt, and with a digit it is a dead key in many layouts.
        if key.alt && c.is_ascii_digit() {
            return None;
        }
        return Some(with_alt(key.alt, &[control_byte(c)?]));
    }
    let c = if key.shift { c.to_ascii_uppercase() } else { c };
    Some(with_alt(true, c.encode_utf8(&mut [0; 4]).as_bytes()))
}

/// As in xterm, which takes this from `XkbToControl` in libX11.
fn control_byte(c: char) -> Option<u8> {
    match c {
        ' ' | '2' => Some(0x00),
        '3'..='7' => Some(c as u8 - b'3' + 0x1b),
        '8' => Some(0x7f),
        '/' => Some(0x1f),
        '?' => Some(0x7f),
        '@'..='_' | 'a'..='z' => Some(c as u8 & 0x1f),
        _ => None,
    }
}

/// Alt puts an escape character before the bytes.
fn with_alt(alt: bool, bytes: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(bytes.len() + 1);
    if alt {
        output.push(0x1b);
    }
    output.extend_from_slice(bytes);
    output
}

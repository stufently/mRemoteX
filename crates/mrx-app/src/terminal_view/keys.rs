//! Which key presses go to the program in the terminal.

use gpui_kit::Keystroke;
use mrx_term::{InputMode, KeyPress, encode_key};

pub(super) enum KeyAction {
    /// Bytes for the program.
    Send(Vec<u8>),
    /// Copy the selection to the clipboard.
    Copy,
    /// Paste the clipboard.
    Paste,
    /// Not for the terminal: the application handles the key, or it types text,
    /// which arrives through text input.
    Pass,
}

/// `shift` is the state of the Shift key. GPUI on Windows clears it in `keystroke` if the
/// name already includes it: Shift+6 is "^" or, in a Russian layout, ":".
pub(super) fn key_action(
    keystroke: &Keystroke,
    shift: bool,
    scan_code: Option<u16>,
    mode: InputMode,
) -> KeyAction {
    let modifiers = keystroke.modifiers;
    // Ctrl+Tab switches tabs, Alt+F4 closes the window and F11 alone fills the screen. The Windows
    // key is for the system.
    if modifiers.platform
        || modifiers.control && keystroke.key == "tab"
        || modifiers.alt && keystroke.key == "f4"
        || !modifiers.modified() && !shift && keystroke.key == "f11"
    {
        return KeyAction::Pass;
    }
    let key = us_key(&keystroke.key).unwrap_or(&keystroke.key);
    // The next waiting agent, the search, the line for a quick connection and the side.
    let is_ours = matches!(key, "j" | "J" | "f" | "F" | "n" | "N" | "b" | "B");
    if modifiers.control && modifiers.shift && !modifiers.alt && is_ours {
        return KeyAction::Pass;
    }
    // Ctrl+Shift+V and Shift+Insert.
    let paste = if modifiers.control { "v" } else { "insert" };
    if modifiers.shift && !modifiers.alt && key == paste {
        return KeyAction::Paste;
    }
    if modifiers.control && modifiers.shift && !modifiers.alt && key == "c" {
        return KeyAction::Copy;
    }
    let press = KeyPress {
        key,
        key_char: keystroke.key_char.as_deref(),
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
    };
    let bytes = encode_key(&press, mode).or_else(|| {
        // The name comes first: "/" of a German layout is Shift+7.
        let key = us_key_by_scan_code(scan_code?, shift)?;
        encode_key(&KeyPress { key, ..press }, mode)
    });
    bytes.map_or(KeyAction::Pass, KeyAction::Send)
}

/// Name in the US layout of the key with this scan code (set 1). Only the keys that
/// have a control character there and another name in Cyrillic layouts: digits have the
/// same name. With more keys, Ctrl+, of a French layout would be Ctrl+M, which is Enter.
fn us_key_by_scan_code(code: u16, shift: bool) -> Option<&'static str> {
    Some(match (code, shift) {
        (0x03, true) => "@",
        (0x07, true) => "^",
        (0x35, false) => "/",
        (0x35, true) => "?",
        _ => return None,
    })
}

/// Name in the US layout of a key that a Russian or Ukrainian layout names with
/// a Cyrillic letter.
///
/// GPUI passes neither the scan code nor the virtual key. On Windows it names
/// letter keys "a" to "z" in these layouts too, but asks the layout for the name
/// of the other keys: Ctrl+[ comes as Ctrl+х. The letters are here as a
/// fallback. With Shift the name can be a capital letter.
fn us_key(key: &str) -> Option<&'static str> {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    Some(match c.to_lowercase().next()? {
        'ё' => "`",
        'й' => "q",
        'ц' => "w",
        'у' => "e",
        'к' => "r",
        'е' => "t",
        'н' => "y",
        'г' => "u",
        'ш' => "i",
        'щ' => "o",
        'з' => "p",
        'х' => "[",
        'ъ' | 'ї' => "]",
        'ф' => "a",
        'ы' | 'і' => "s",
        'в' => "d",
        'а' => "f",
        'п' => "g",
        'р' => "h",
        'о' => "j",
        'л' => "k",
        'д' => "l",
        'ж' => ";",
        'э' | 'є' => "'",
        'я' => "z",
        'ч' => "x",
        'с' => "c",
        'м' => "v",
        'и' => "b",
        'т' => "n",
        'ь' => "m",
        'б' => ",",
        'ю' => ".",
        _ => return None,
    })
}

#[cfg(test)]
mod tests;

//! Which key presses go to the program in the terminal.

use gpui_kit::Keystroke;
use mrx_term::{InputMode, KeyPress, encode_key};

pub(super) enum KeyAction {
    /// Bytes for the program.
    Send(Vec<u8>),
    /// Paste the clipboard.
    Paste,
    /// Not for the terminal: the application handles the key, or it types text,
    /// which arrives through text input.
    Pass,
}

pub(super) fn key_action(
    keystroke: &Keystroke,
    _shift: bool,
    _scan_code: Option<u16>,
    mode: InputMode,
) -> KeyAction {
    let modifiers = keystroke.modifiers;
    // Ctrl+Tab switches tabs and Alt+F4 closes the window. The Windows key is
    // for the system.
    if modifiers.platform
        || modifiers.control && keystroke.key == "tab"
        || modifiers.alt && keystroke.key == "f4"
    {
        return KeyAction::Pass;
    }
    let key = us_key(&keystroke.key).unwrap_or(&keystroke.key);
    // Ctrl+Shift+V and Shift+Insert.
    let paste = if modifiers.control { "v" } else { "insert" };
    if modifiers.shift && !modifiers.alt && key == paste {
        return KeyAction::Paste;
    }
    let press = KeyPress {
        key,
        key_char: keystroke.key_char.as_deref(),
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
    };
    encode_key(&press, mode).map_or(KeyAction::Pass, KeyAction::Send)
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

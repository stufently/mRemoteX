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

pub(super) fn key_action(keystroke: &Keystroke, mode: InputMode) -> KeyAction {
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
mod tests {
    use gpui_kit::Modifiers;

    use super::*;

    const CTRL: Modifiers = Modifiers {
        control: true,
        alt: false,
        shift: false,
        platform: false,
        function: false,
    };
    const ALT: Modifiers = Modifiers {
        control: false,
        alt: true,
        ..CTRL
    };
    const CTRL_SHIFT: Modifiers = Modifiers {
        shift: true,
        ..CTRL
    };

    fn action(modifiers: Modifiers, key: &str, key_char: Option<&str>) -> KeyAction {
        let keystroke = Keystroke {
            modifiers,
            key: key.into(),
            key_char: key_char.map(Into::into),
        };
        key_action(&keystroke, InputMode::default())
    }

    fn sent(modifiers: Modifiers, key: &str) -> Option<Vec<u8>> {
        match action(modifiers, key, None) {
            KeyAction::Send(bytes) => Some(bytes),
            _ => None,
        }
    }

    #[test]
    fn russian_layout_keeps_control_keys() {
        let russian = "йцукенгшщзхъфывапролджэячсмитьбюё";
        let us = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
        assert_eq!(russian.chars().count(), us.chars().count());
        for (cyrillic, latin) in russian.chars().zip(us.chars()) {
            for cyrillic in [cyrillic.to_string(), cyrillic.to_uppercase().to_string()] {
                for modifiers in [CTRL, ALT] {
                    let expected = sent(modifiers, &latin.to_string());
                    assert_eq!(sent(modifiers, &cyrillic), expected, "{cyrillic} {latin}");
                }
            }
        }
        assert_eq!(sent(CTRL, "с").as_deref(), Some(&b"\x03"[..]));
        assert_eq!(sent(CTRL, "х").as_deref(), Some(&b"\x1b"[..]));
        assert_eq!(sent(CTRL, "ъ").as_deref(), Some(&b"\x1d"[..]));
        assert_eq!(sent(CTRL, "\\").as_deref(), Some(&b"\x1c"[..]));
    }

    #[test]
    fn application_keys_do_not_reach_the_program() {
        for (modifiers, key) in [
            (ALT, "f4"),
            (CTRL, "tab"),
            (CTRL_SHIFT, "tab"),
            (Modifiers::windows(), "up"),
        ] {
            assert!(matches!(action(modifiers, key, None), KeyAction::Pass));
        }
        assert!(sent(Modifiers::none(), "tab").is_some());
        assert!(sent(Modifiers::none(), "f4").is_some());
    }

    #[test]
    fn ctrl_shift_v_pastes_in_both_layouts() {
        for key in ["v", "м", "М"] {
            assert!(matches!(action(CTRL_SHIFT, key, None), KeyAction::Paste));
        }
        assert_eq!(sent(CTRL, "v").as_deref(), Some(&b"\x16"[..]));
    }

    #[test]
    fn only_shift_with_insert_pastes() {
        let paste = action(Modifiers::shift(), "insert", None);
        assert!(matches!(paste, KeyAction::Paste));
        let alt_shift = Modifiers { shift: true, ..ALT };
        for (modifiers, bytes) in [
            (Modifiers::none(), "\x1b[2~"),
            (CTRL, "\x1b[2;5~"),
            (CTRL_SHIFT, "\x1b[2;6~"),
            (alt_shift, "\x1b[2;4~"),
        ] {
            assert_eq!(sent(modifiers, "insert").as_deref(), Some(bytes.as_bytes()));
        }
    }

    #[test]
    fn typed_text_is_left_to_text_input() {
        let alt_gr = Modifiers { alt: true, ..CTRL };
        for (modifiers, key, text) in [
            (Modifiers::none(), "a", "a"),
            (Modifiers::none(), "с", "с"),
            (alt_gr, "q", "@"),
        ] {
            assert!(matches!(
                action(modifiers, key, Some(text)),
                KeyAction::Pass
            ));
        }
    }
}

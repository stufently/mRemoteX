mod digits;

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
    key_action(&keystroke, modifiers.shift, None, InputMode::default())
}

fn sent(modifiers: Modifiers, key: &str) -> Option<Vec<u8>> {
    bytes(action(modifiers, key, None))
}

/// Ctrl with the key that has this scan code. Like GPUI on Windows, does not report
/// Shift together with the name: ":" already is Shift+6.
fn sent_with_ctrl(shift: bool, key: &str, scan_code: u16) -> Option<Vec<u8>> {
    let keystroke = Keystroke {
        modifiers: CTRL,
        key: key.into(),
        key_char: None,
    };
    bytes(key_action(
        &keystroke,
        shift,
        Some(scan_code),
        InputMode::default(),
    ))
}

fn bytes(action: KeyAction) -> Option<Vec<u8>> {
    match action {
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
        (CTRL_SHIFT, "j"),
        (CTRL_SHIFT, "О"),
        (CTRL_SHIFT, "f"),
        (CTRL_SHIFT, "А"),
        (CTRL_SHIFT, "n"),
        (CTRL_SHIFT, "Т"),
        (CTRL_SHIFT, "b"),
        (CTRL_SHIFT, "И"),
        (Modifiers::none(), "f11"),
        (Modifiers::windows(), "up"),
    ] {
        assert!(matches!(action(modifiers, key, None), KeyAction::Pass));
    }
    assert!(sent(Modifiers::none(), "tab").is_some());
    assert_eq!(sent(CTRL, "j").as_deref(), Some(&b"\n"[..]));
    assert!(sent(Modifiers::none(), "f4").is_some());
    for modifiers in [Modifiers::shift(), CTRL, ALT] {
        assert!(sent(modifiers, "f11").is_some());
    }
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

#[test]
fn russian_layout_has_the_control_keys_of_digits_and_slash() {
    // Ctrl+/ and Ctrl+Shift+/.
    assert_eq!(
        sent_with_ctrl(false, ".", 0x35).as_deref(),
        Some(&b"\x1f"[..])
    );
    assert_eq!(
        sent_with_ctrl(true, ",", 0x35).as_deref(),
        Some(&b"\x7f"[..])
    );
    // Ctrl+Shift+2 and Ctrl+Shift+6.
    assert_eq!(
        sent_with_ctrl(true, "\"", 0x03).as_deref(),
        Some(&b"\0"[..])
    );
    assert_eq!(
        sent_with_ctrl(true, ":", 0x07).as_deref(),
        Some(&b"\x1e"[..])
    );
    let keystroke = Keystroke {
        modifiers: CTRL_SHIFT,
        key: ":".into(),
        key_char: None,
    };
    let with_shift = key_action(&keystroke, true, Some(0x07), InputMode::default());
    assert_eq!(bytes(with_shift).as_deref(), Some(&b"\x1e"[..]));

    // Nobody knows which key it was.
    assert_eq!(sent(CTRL, "."), None);
    assert_eq!(sent(CTRL_SHIFT, ":"), None);
}

#[test]
fn the_scan_code_only_helps_keys_without_a_control_character() {
    // Z of Dvorak is the slash key of the US layout, and "/" of a German layout is
    // Shift+7.
    assert_eq!(
        sent_with_ctrl(false, "z", 0x35).as_deref(),
        Some(&b"\x1a"[..])
    );
    assert_eq!(
        sent_with_ctrl(false, "/", 0x08).as_deref(),
        Some(&b"\x1f"[..])
    );
    // The comma of a French layout is the M key. Ctrl+M would be Enter.
    assert_eq!(sent_with_ctrl(false, ",", 0x32), None);
    // Text stays text, also with AltGr.
    let alt_gr = Modifiers { alt: true, ..CTRL };
    for modifiers in [Modifiers::none(), alt_gr] {
        let keystroke = Keystroke {
            modifiers,
            key: ".".into(),
            key_char: Some(".".into()),
        };
        let action = key_action(&keystroke, false, Some(0x35), InputMode::default());
        assert!(matches!(action, KeyAction::Pass));
    }
}

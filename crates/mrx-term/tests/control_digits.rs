//! Ctrl with a digit, as xterm sends it.

use mrx_term::{InputMode, KeyPress, encode_key};

fn encoded(key: &str, alt: bool) -> Option<Vec<u8>> {
    let press = KeyPress {
        key,
        key_char: None,
        ctrl: true,
        alt,
        shift: false,
    };
    encode_key(&press, InputMode::default())
}

/// `XkbToControl` in libX11 has this table, and xterm takes the text of a key from there.
#[test]
fn ctrl_with_a_digit_is_a_control_character() {
    for (key, byte) in [
        ("2", 0x00),
        ("3", 0x1b),
        ("4", 0x1c),
        ("5", 0x1d),
        ("6", 0x1e),
        ("7", 0x1f),
        ("8", 0x7f),
    ] {
        assert_eq!(encoded(key, false), Some(vec![byte]), "{key}");
    }
    for key in ["0", "1", "9"] {
        assert_eq!(encoded(key, false), None, "{key}");
    }
}

/// AltGr looks like Ctrl+Alt, and with a digit it is a dead key in many layouts.
#[test]
fn alt_gr_with_a_digit_is_left_to_the_layout() {
    for key in ["2", "3", "4", "5", "6", "7", "8"] {
        assert_eq!(encoded(key, true), None, "{key}");
    }
}

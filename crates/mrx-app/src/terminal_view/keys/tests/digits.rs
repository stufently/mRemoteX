//! Ctrl with the keys of the digits.

use super::*;

/// Russian and US layouts name these keys alike.
#[test]
fn ctrl_with_a_digit_sends_what_xterm_sends() {
    for (key, scan_code, byte) in [
        ("2", 0x03, 0x00),
        ("3", 0x04, 0x1b),
        ("4", 0x05, 0x1c),
        ("5", 0x06, 0x1d),
        ("6", 0x07, 0x1e),
        ("7", 0x08, 0x1f),
        ("8", 0x09, 0x7f),
    ] {
        assert_eq!(sent_with_ctrl(false, key, scan_code), Some(vec![byte]));
        assert_eq!(sent(CTRL, key), Some(vec![byte]), "{key}");
    }
}

/// The digits of a French layout need Shift. Without it these keys are é and -.
#[test]
fn a_key_that_is_no_digit_does_not_become_one() {
    assert_eq!(sent_with_ctrl(false, "é", 0x03), None);
    assert_eq!(sent_with_ctrl(false, "-", 0x07), None);
    assert_eq!(sent_with_ctrl(true, "6", 0x07), Some(vec![0x1e]));
}

#[test]
fn a_dead_key_is_left_to_the_layout() {
    // AltGr+4 of a Spanish layout is a tilde for the next letter.
    let alt_gr = Modifiers { alt: true, ..CTRL };
    assert!(matches!(action(alt_gr, "4", None), KeyAction::Pass));
}

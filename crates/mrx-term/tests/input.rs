use mrx_term::{InputMode, KeyPress, encode_key, encode_paste, paste_needs_confirmation};

fn k(key: &str, ctrl: bool, alt: bool, shift: bool) -> KeyPress<'_> {
    KeyPress {
        key,
        key_char: None,
        ctrl,
        alt,
        shift,
    }
}

/// Encodes in the default mode and gives the bytes as text.
fn encoded(key: KeyPress<'_>) -> Option<String> {
    encode_key(&key, InputMode::default()).map(|bytes| String::from_utf8(bytes).unwrap())
}

fn bracketed() -> InputMode {
    InputMode {
        bracketed_paste: true,
        ..Default::default()
    }
}

#[test]
fn control_keys() {
    let m = InputMode::default();
    assert_eq!(encode_key(&k("c", true, false, false), m), Some(vec![0x03]));
    assert_eq!(encode_key(&k("[", true, false, false), m), Some(vec![0x1b]));
    assert_eq!(
        encode_key(&k("space", true, false, false), m),
        Some(vec![0x00])
    );
}

#[test]
fn control_covers_letters_and_symbols() {
    for (key, want) in [
        ("a", 0x01),
        ("z", 0x1a),
        ("@", 0x00),
        ("\\", 0x1c),
        ("]", 0x1d),
        ("^", 0x1e),
        ("_", 0x1f),
        ("/", 0x1f),
        ("?", 0x7f),
    ] {
        assert_eq!(
            encode_key(&k(key, true, false, false), InputMode::default()),
            Some(vec![want]),
            "{key}"
        );
    }
    for key in ["1", ";", "é", "х"] {
        assert_eq!(encoded(k(key, true, false, false)), None, "{key}");
    }
}

#[test]
fn copy_and_paste_shortcuts_send_nothing() {
    assert_eq!(encoded(k("c", true, false, true)), None);
    assert_eq!(encoded(k("v", true, false, true)), None);
    assert_eq!(encoded(k("a", true, false, true)).as_deref(), Some("\x01"));
}

#[test]
fn ctrl_c_on_russian_layout() {
    let p = KeyPress {
        key: "c",
        key_char: Some("с"),
        ctrl: true,
        alt: false,
        shift: false,
    };
    assert_eq!(encode_key(&p, InputMode::default()), Some(vec![0x03]));
}

#[test]
fn altgr_text_is_not_a_shortcut() {
    let p = KeyPress {
        key: "q",
        key_char: Some("@"),
        ctrl: true,
        alt: true,
        shift: false,
    };
    assert_eq!(encode_key(&p, InputMode::default()), None);
}

#[test]
fn ctrl_alt_letter_without_text_is_a_shortcut() {
    assert_eq!(
        encoded(k("c", true, true, false)).as_deref(),
        Some("\x1b\x03")
    );
}

#[test]
fn arrows_follow_cursor_mode() {
    let app = InputMode {
        app_cursor: true,
        ..Default::default()
    };
    assert_eq!(
        encode_key(&k("up", false, false, false), InputMode::default()),
        Some(b"\x1b[A".to_vec())
    );
    for (key, want) in [
        ("up", "\x1bOA"),
        ("down", "\x1bOB"),
        ("right", "\x1bOC"),
        ("left", "\x1bOD"),
        ("home", "\x1bOH"),
        ("end", "\x1bOF"),
    ] {
        assert_eq!(
            encode_key(&k(key, false, false, false), app),
            Some(want.as_bytes().to_vec()),
            "{key}"
        );
    }
    assert_eq!(
        encode_key(&k("up", true, false, false), app),
        Some(b"\x1b[1;5A".to_vec())
    );
}

#[test]
fn editing_keys() {
    let m = InputMode::default();
    for (key, want) in [
        ("enter", "\r"),
        ("tab", "\t"),
        ("backspace", "\x7f"),
        ("escape", "\x1b"),
        ("delete", "\x1b[3~"),
        ("home", "\x1b[H"),
        ("end", "\x1b[F"),
        ("pageup", "\x1b[5~"),
        ("pagedown", "\x1b[6~"),
        ("insert", "\x1b[2~"),
        ("f1", "\x1bOP"),
        ("f5", "\x1b[15~"),
        ("f12", "\x1b[24~"),
    ] {
        assert_eq!(
            encode_key(&k(key, false, false, false), m),
            Some(want.as_bytes().to_vec()),
            "{key}"
        );
    }
    assert_eq!(
        encode_key(&k("tab", false, false, true), m),
        Some(b"\x1b[Z".to_vec())
    );
}

#[test]
fn modifiers_follow_xterm() {
    for (key, want) in [
        (k("left", false, false, true), "\x1b[1;2D"),
        (k("right", false, true, false), "\x1b[1;3C"),
        (k("home", true, false, false), "\x1b[1;5H"),
        (k("end", true, true, true), "\x1b[1;8F"),
        (k("delete", true, false, false), "\x1b[3;5~"),
        (k("pageup", false, false, true), "\x1b[5;2~"),
        (k("f1", false, false, true), "\x1b[1;2P"),
        (k("f4", true, false, false), "\x1b[1;5S"),
        (k("f5", false, true, true), "\x1b[15;4~"),
    ] {
        assert_eq!(encoded(key).as_deref(), Some(want), "{}", key.key);
    }
}

#[test]
fn function_keys_skip_the_codes_xterm_skips() {
    for (key, want) in [
        ("f2", "\x1bOQ"),
        ("f3", "\x1bOR"),
        ("f4", "\x1bOS"),
        ("f6", "\x1b[17~"),
        ("f7", "\x1b[18~"),
        ("f8", "\x1b[19~"),
        ("f9", "\x1b[20~"),
        ("f10", "\x1b[21~"),
        ("f11", "\x1b[23~"),
    ] {
        assert_eq!(
            encoded(k(key, false, false, false)).as_deref(),
            Some(want),
            "{key}"
        );
    }
}

#[test]
fn simple_keys_with_modifiers() {
    for (key, want) in [
        (k("enter", false, true, false), "\x1b\r"),
        (k("enter", false, false, true), "\r"),
        (k("backspace", true, false, false), "\x08"),
        (k("backspace", false, true, false), "\x1b\x7f"),
    ] {
        assert_eq!(encoded(key).as_deref(), Some(want), "{}", key.key);
    }
}

#[test]
fn plain_text_goes_through_ime() {
    assert_eq!(
        encode_key(&k("a", false, false, false), InputMode::default()),
        None
    );
    assert_eq!(encoded(k("a", false, false, true)), None);
    assert_eq!(encoded(k("space", false, false, false)), None);
}

#[test]
fn alt_letter_has_escape_prefix() {
    assert_eq!(
        encode_key(&k("b", false, true, false), InputMode::default()),
        Some(b"\x1bb".to_vec())
    );
    assert_eq!(encoded(k("b", false, true, true)).as_deref(), Some("\x1bB"));
    assert_eq!(
        encoded(k("space", false, true, false)).as_deref(),
        Some("\x1b ")
    );
}

#[test]
fn alt_letter_on_russian_layout() {
    let p = KeyPress {
        key_char: Some("и"),
        ..k("b", false, true, false)
    };
    assert_eq!(encoded(p).as_deref(), Some("\x1bb"));
}

#[test]
fn unknown_keys_send_nothing() {
    for key in ["", "menu", "back", "f13"] {
        for (ctrl, alt) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(encoded(k(key, ctrl, alt, false)), None, "{key}");
        }
    }
}

#[test]
fn paste_cannot_break_out() {
    let m = InputMode {
        bracketed_paste: true,
        ..Default::default()
    };
    assert_eq!(
        encode_paste("a\r\nb\x1b[201~c", m),
        b"\x1b[200~a\rb[201~c\x1b[201~".to_vec()
    );
    assert_eq!(encode_paste("a\nb", InputMode::default()), b"a\rb".to_vec());
}

#[test]
fn nested_paste_end_cannot_break_out() {
    for text in [
        "\x1b\x1b[201~[201~x",
        "\x1b[20\x1b[201~1~x",
        "\x1b\x00[201~x",
        "\u{9b}201~x",
    ] {
        let bytes = encode_paste(text, bracketed());
        let inner = bytes
            .strip_prefix(b"\x1b[200~")
            .and_then(|rest| rest.strip_suffix(b"\x1b[201~"))
            .unwrap();
        let inner = std::str::from_utf8(inner).unwrap();
        assert!(!inner.contains(char::is_control), "{text:?}");
        assert!(inner.ends_with('x'), "{text:?}");
    }
}

#[test]
fn paste_drops_control_characters() {
    // Ctrl+C, Ctrl+D, Ctrl+O and others would act as commands.
    let text = "a\x03b\x04\x0f\x1b\x7f\u{85}\tп🙂\r";
    assert_eq!(
        encode_paste(text, InputMode::default()),
        "ab\tп🙂\r".as_bytes()
    );
    assert_eq!(
        encode_paste(text, bracketed()),
        "\x1b[200~ab\tп🙂\r\x1b[201~".as_bytes()
    );
}

#[test]
fn paste_line_ends_become_carriage_returns() {
    assert_eq!(
        encode_paste("a\r\nb\nc\rd\n\ne\r\r\n", InputMode::default()),
        b"a\rb\rc\rd\r\re\r\r"
    );
}

#[test]
fn multiline_paste_needs_confirmation() {
    let on = bracketed();
    for t in ["a\nb", "a\r", "ls\n"] {
        assert!(paste_needs_confirmation(t, InputMode::default()));
        assert!(!paste_needs_confirmation(t, on));
    }
    assert!(!paste_needs_confirmation("ls", InputMode::default()));
}

//! Numbers that somebody has typed or written into the file.

use std::fs;

use mrx_store::{Settings, load_settings, save_settings};

use super::{NAME, other, text};

#[test]
fn scrollback_is_limited() {
    let dir = tempfile::tempdir().unwrap();
    for (lines, expected) in [
        (0, 100),
        (99, 100),
        (100, 100),
        (100_000, 100_000),
        (100_001, 100_000),
        (u32::MAX, 100_000),
    ] {
        let settings = Settings {
            scrollback: lines,
            ..other()
        };
        save_settings(dir.path(), &settings).unwrap();
        assert_eq!(load_settings(dir.path()).0.scrollback, expected);
        // Somebody has written it with an editor.
        let edited = text(dir.path()).replace(
            &format!("\"scrollback\": {expected}"),
            &format!("\"scrollback\": {lines}"),
        );
        fs::write(dir.path().join(NAME), edited).unwrap();
        let (settings, warning) = load_settings(dir.path());
        assert_eq!((settings.scrollback, warning), (expected, None));
    }
}

/// With 0 nothing could connect.
#[test]
fn the_other_numbers_are_limited_too() {
    let dir = tempfile::tempdir().unwrap();
    for (seconds, width, expected) in [(0, 0, (1, 120)), (u16::MAX, u16::MAX, (600, 1000))] {
        let settings = Settings {
            connect_timeout_secs: seconds,
            tree_width: width,
            ..other()
        };
        save_settings(dir.path(), &settings).unwrap();
        let (settings, _) = load_settings(dir.path());
        let found = (settings.connect_timeout_secs, settings.tree_width);
        assert_eq!(found, expected);
    }
}

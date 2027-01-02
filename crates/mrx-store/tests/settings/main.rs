//! `settings.json`.

#[path = "../common/mod.rs"]
mod common;
mod limits;

use std::fs;
use std::path::Path;

use mrx_store::{
    DoubleClick, Kdf, Settings, SettingsError, ThemeChoice, Warning, WindowPlace, load_settings,
    save_settings,
};
use serde_json::Value;

use common::{example, files, named, open, save_all};

const NAME: &str = "settings.json";

fn other() -> Settings {
    Settings {
        theme: ThemeChoice::Dark,
        right_click_pastes: false,
        scrollback: 500,
        connect_timeout_secs: 7,
        window: Some(WindowPlace {
            x: -1200,
            y: 40,
            width: 900,
            height: 700,
            maximized: true,
        }),
        tree_width: 300,
        double_click: DoubleClick::Sessions,
        notifications: false,
        notify_ended: false,
        notify_messages: false,
        notify_text: false,
        notify_answer: false,
        side_hidden: true,
        properties_hidden: true,
    }
}

fn text(dir: &Path) -> String {
    fs::read_to_string(dir.join(NAME)).unwrap()
}

/// Every name in the file, with the names around it.
fn fields(value: &Value, path: &str, found: &mut Vec<String>) {
    if let Value::Object(fields_here) = value {
        for (name, value) in fields_here {
            let path = format!("{path}/{name}");
            fields(value, &path, found);
            found.push(path);
        }
    }
}

/// The file can be read without the master password. Before a name is added here: can its value
/// tell about a server, a user or a folder?
#[test]
fn settings_have_no_connection_data() {
    let dir = tempfile::tempdir().unwrap();
    save_settings(dir.path(), &other()).unwrap();
    let json: Value = serde_json::from_str(&text(dir.path())).unwrap();
    let mut found = Vec::new();
    fields(&json, "", &mut found);
    found.sort();
    let expected = [
        "/connect_timeout_secs",
        "/double_click",
        "/notifications",
        "/notify_answer",
        "/notify_ended",
        "/notify_messages",
        "/notify_text",
        "/properties_hidden",
        "/right_click_pastes",
        "/scrollback",
        "/side_hidden",
        "/theme",
        "/tree_width",
        "/version",
        "/window",
        "/window/height",
        "/window/maximized",
        "/window/width",
        "/window/x",
        "/window/y",
    ];
    assert_eq!(found, expected);
    // The only texts are words of the program.
    assert_eq!(json["theme"], "dark");
    assert_eq!(json["double_click"], "sessions");
    assert!(!json.to_string().contains(dir.path().to_str().unwrap()));
}

#[test]
fn settings_come_back() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load_settings(dir.path()), (Settings::default(), None));
    assert_eq!(Settings::default().theme, ThemeChoice::Dark);
    assert!(files(dir.path()).is_empty(), "reading writes nothing");
    let like_windows = Settings {
        theme: ThemeChoice::System,
        ..other()
    };
    for settings in [other(), like_windows, Settings::default()] {
        save_settings(dir.path(), &settings).unwrap();
        assert_eq!(load_settings(dir.path()), (settings, None));
        assert_eq!(files(dir.path()).len(), 1);
    }
}

/// Up to test.18 every file had "system", also if nobody had chosen a theme.
#[test]
fn a_theme_that_nobody_chose_is_the_dark_one() {
    let dir = tempfile::tempdir().unwrap();
    save_settings(dir.path(), &other()).unwrap();
    let old = text(dir.path()).replace("\"dark\"", "\"system\"");
    assert!(old.contains("\"system\""));
    fs::write(dir.path().join(NAME), old).unwrap();
    assert_eq!(load_settings(dir.path()), (other(), None));
}

/// An older program refuses a file with a name that it does not know.
#[test]
fn later_settings_are_in_the_file_only_if_they_are_unusual() {
    let dir = tempfile::tempdir().unwrap();
    let usual = Settings {
        double_click: DoubleClick::Shell,
        notifications: true,
        notify_ended: true,
        notify_messages: true,
        notify_text: true,
        notify_answer: true,
        side_hidden: false,
        properties_hidden: false,
        ..other()
    };
    save_settings(dir.path(), &usual).unwrap();
    for name in [
        "double_click",
        "notifications",
        "notify",
        "side_hidden",
        "properties_hidden",
    ] {
        assert!(!text(dir.path()).contains(name), "{name}");
    }
    assert_eq!(load_settings(dir.path()), (usual, None));
}

#[test]
fn damaged_settings_become_defaults_and_are_kept() {
    let good = {
        let dir = tempfile::tempdir().unwrap();
        save_settings(dir.path(), &other()).unwrap();
        text(dir.path())
    };
    for damaged in [
        "{ damaged".to_owned(),
        good[..good.len() / 2].to_owned(),
        good.replace("\"version\": 1", "\"version\": 0"),
        good.replace("\"theme\"", "\"host\": \"a\", \"theme\""),
        good.replace("\"dark\"", "\"blue\""),
    ] {
        assert_ne!(damaged, good);
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(NAME), &damaged).unwrap();
        let expected = (Settings::default(), Some(Warning::SettingsDamaged));
        assert_eq!(load_settings(dir.path()), expected, "{damaged}");
        assert_eq!(text(dir.path()), damaged, "reading writes nothing");
        for settings in [other(), Settings::default()] {
            save_settings(dir.path(), &settings).unwrap();
            assert_eq!(load_settings(dir.path()), (settings, None));
        }
        let kept = named(&files(dir.path()), "settings.json.damaged-");
        assert_eq!(kept, [damaged.into_bytes()]);
    }
}

#[test]
fn newer_settings_are_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let newer = r#"{"version": 2, "theme": "sepia"}"#;
    fs::write(dir.path().join(NAME), newer).unwrap();
    let expected = (Settings::default(), Some(Warning::SettingsNewer));
    assert_eq!(load_settings(dir.path()), expected);
    let saved = save_settings(dir.path(), &other());
    assert!(
        matches!(saved, Err(SettingsError::Newer { version: 2 })),
        "{saved:?}"
    );
    assert_eq!(text(dir.path()), newer);
    assert_eq!(files(dir.path()).len(), 1);
}

/// Not the same as damaged: it can be good.
#[test]
fn settings_that_cannot_be_read_stay() {
    let dir = tempfile::tempdir().unwrap();
    let there = dir.path().join(NAME);
    fs::create_dir(&there).unwrap();
    let (settings, warning) = load_settings(dir.path());
    assert_eq!(settings, Settings::default());
    assert!(
        matches!(warning, Some(Warning::SettingsUnreadable(_))),
        "{warning:?}"
    );
    let saved = save_settings(dir.path(), &other());
    assert!(matches!(saved, Err(SettingsError::Io(_))), "{saved:?}");
    assert!(there.is_dir());
}

#[test]
fn a_master_password_leaves_the_settings_alone() {
    let dir = tempfile::tempdir().unwrap();
    save_settings(dir.path(), &other()).unwrap();
    fs::write(dir.path().join("settings.json.damaged-1"), "{").unwrap();
    let before = files(dir.path());
    let (mut store, ..) = open(dir.path());
    save_all(&mut store, &example().0);
    let extra = store.extra_files().unwrap();
    assert_eq!(extra, mrx_store::ExtraFiles::default());
    let password = "correct horse battery".into();
    store
        .set_master_password_with(&password, &[], Kdf::MIN)
        .unwrap();
    let after = files(dir.path());
    for (name, content) in before {
        assert_eq!(after[&name], content, "{name}");
    }
}

//! A `settings.json` that this program cannot use.

use std::fs;

use mrx_store::{Settings, load_settings, save_settings};

use super::files::{files, folder};
use super::*;
use crate::saver::End;
use crate::settings;

const LONG: Duration = Duration::from_secs(20);

#[gpui_kit::test]
async fn unusable_settings_are_named(cx: &mut TestAppContext) {
    let dir = folder();
    std::fs::write(dir.path().join("settings.json"), r#"{"version":2}"#).unwrap();
    let before = files(dir.path());
    let fixture = Fixture::with_folder(dir, cx).await;
    let texts = fixture.texts(cx);
    assert!(
        texts.contains("settings.json is from a newer version"),
        "{texts}"
    );
    fixture.click("settings-read", cx);
    assert!(!fixture.texts(cx).contains("settings.json"));
    fixture.window(cx, |_, cx| {
        settings::change(cx, |settings| settings.scrollback = 500);
    });
    let start = Instant::now();
    while !fixture.texts(cx).contains("are not saved") {
        assert!(start.elapsed() < LONG, "timed out");
    }
    // It is no change of the document.
    assert!(
        fixture
            .workspace(cx)
            .unwrap()
            .read_with(cx, |workspace, _| workspace.is_saved())
    );
    assert_eq!(files(fixture.dir.path()), before);
}

/// It can be good, and only another program has it open for a moment.
#[gpui_kit::test]
async fn settings_that_were_not_read_are_not_replaced(cx: &mut TestAppContext) {
    let dir = folder();
    let path = dir.path().join("settings.json");
    fs::create_dir(&path).unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    let texts = fixture.texts(cx);
    assert!(texts.contains("settings.json cannot be read"), "{texts}");
    assert!(texts.contains("does not save any until"), "{texts}");

    fs::remove_dir(&path).unwrap();
    let good = Settings {
        scrollback: 500,
        connect_timeout_secs: 7,
        ..Settings::default()
    };
    save_settings(fixture.dir.path(), &good).unwrap();
    fixture.window(cx, |_, cx| {
        settings::change(cx, |settings| settings.right_click_pastes = false);
        assert!(!settings::current(cx).right_click_pastes, "it counts now");
    });
    // The end saves the place of the window.
    fixture.window(cx, |_, cx| settings::save(cx));
    assert!(fixture.close(cx));
    assert_eq!(fixture.end.finish_all(LONG), End::Done);
    assert_eq!(load_settings(fixture.dir.path()), (good, None));
}

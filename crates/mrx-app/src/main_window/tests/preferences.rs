//! The dialog of the settings and what they change.

use gpui_kit::component::ActiveTheme as _;
use mrx_store::{Settings, ThemeChoice, load_settings, save_settings};

use super::files::{files, folder};
use super::fixture::open_folder;
use super::*;
use crate::saver::End;
use crate::settings;

const LONG: Duration = Duration::from_secs(20);

impl Fixture {
    fn is_dark(&self, cx: &mut TestAppContext) -> bool {
        self.window(cx, |_, cx| cx.theme().mode.is_dark())
    }

    fn settings(&self, cx: &mut TestAppContext) -> Settings {
        self.window(cx, |_, cx| settings::current(cx))
    }

    /// Closes the program and reads the file.
    fn saved(self, cx: &mut TestAppContext) -> Settings {
        self.window(cx, |_, cx| settings::save(cx));
        assert!(self.close(cx));
        assert_eq!(self.end.finish(LONG), End::Done);
        load_settings(self.dir.path()).0
    }
}

#[gpui_kit::test]
async fn the_theme_follows_the_choice(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    // The system of the tests is light, and GPUI has no way to change that from here.
    for (theme, dark) in [
        (ThemeChoice::Dark, true),
        (ThemeChoice::System, false),
        (ThemeChoice::Dark, true),
        (ThemeChoice::Light, false),
    ] {
        fixture.window(cx, |_, cx| {
            settings::change(cx, |settings| settings.theme = theme);
        });
        assert_eq!(fixture.is_dark(cx), dark, "{theme:?}");
    }
    assert_eq!(fixture.saved(cx).theme, ThemeChoice::Light);
}

#[gpui_kit::test]
async fn settings_count_from_the_start(cx: &mut TestAppContext) {
    let dir = folder();
    let saved = Settings {
        theme: ThemeChoice::Dark,
        scrollback: 500,
        connect_timeout_secs: 7,
        right_click_pastes: false,
        ..Settings::default()
    };
    save_settings(dir.path(), &saved).unwrap();
    let before = files(dir.path());
    let fixture = Fixture::with_folder(dir, cx).await;
    assert!(fixture.is_dark(cx));
    let found = fixture.settings(cx);
    assert_eq!((found.scrollback, found.connect_timeout_secs), (500, 7));
    let limit = fixture.window(cx, |_, cx| settings::connect_limit(cx));
    assert_eq!(limit, Duration::from_secs(7));
    assert_eq!(files(fixture.dir.path()), before, "a start writes nothing");
}

#[gpui_kit::test]
async fn the_dialog_changes_the_settings(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.click("settings", cx);
    fixture.click("right-click-pastes", cx);
    let replace = |id: &'static str, text: &str, cx: &mut TestAppContext| {
        fixture.click(id, cx);
        fixture.press("ctrl-a", cx);
        fixture.window(cx, |window, cx| window.input(text, cx));
    };
    for wrong in ["99", "100001", "many", "-5"] {
        replace("scrollback", wrong, cx);
        fixture.press("enter", cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains("from 100 to 100000"), "{wrong}: {texts}");
        assert_eq!(fixture.settings(cx).scrollback, 10_000);
    }
    replace("scrollback", "2000", cx);
    fixture.press("enter", cx);
    assert!(!fixture.texts(cx).contains("from 100 to"));
    assert_eq!(fixture.settings(cx).scrollback, 2000);
    // Leaving the field is enough, and so is closing the dialog.
    replace("connect-limit", "9", cx);
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
    let saved = fixture.saved(cx);
    assert!(!saved.right_click_pastes);
    assert_eq!((saved.scrollback, saved.connect_timeout_secs), (2000, 9));
}

#[gpui_kit::test]
async fn new_tabs_have_the_scrollback_of_the_settings(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.fill_form(port, cx);
    for scrollback in [100, 300] {
        fixture.window(cx, |_, cx| {
            settings::change(cx, |settings| settings.scrollback = scrollback);
        });
        fixture.click("connect", cx);
        // The form forgets it after each connection.
        fixture.type_into("secret", "hunter2", cx);
    }
    let lines: Vec<_> = fixture.update(cx, |main, _, _| {
        let fill = |tab: &mut SessionTab| {
            tab.show(&"line\r\n".repeat(1000));
            tab.measure().0
        };
        main.tabs.iter_mut().map(fill).collect()
    });
    assert_eq!(lines, [100, 300]);
}

#[gpui_kit::test]
async fn load_test_needs_its_flag(cx: &mut TestAppContext) {
    let arguments = |list: &[&str]| settings::is_load_test(list.iter().map(Into::into));
    assert!(arguments(&["mRemoteX.exe", "--load-test"]));
    assert!(!arguments(&["mRemoteX.exe"]) && !arguments(&["--load-test"]));
    for flag in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (mut start, end) = open_folder(dir.path().into());
        start.load_test = flag;
        let fixture = Fixture::open(dir, (start, end), cx).await;
        fixture.wait_for_an_answer(cx);
        assert!(fixture.has("connect", cx));
        for id in ["load-test", "copy-report"] {
            assert_eq!(fixture.has(id, cx), flag, "{id}");
        }
    }
}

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

/// Moving the window is not worth a write for each step, or a question at the end.
#[gpui_kit::test]
async fn the_place_of_the_window_is_saved_at_the_end(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let before = files(fixture.dir.path());
    for width in [700., 800., 900.] {
        cx.simulate_window_resize(fixture.window, size(px(width), px(500.)));
        cx.run_until_parked();
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(files(fixture.dir.path()), before);
    let place = fixture.saved(cx).window.unwrap();
    assert_eq!((place.width, place.height), (900, 500));
}

#[gpui_kit::test]
async fn the_tree_has_a_width(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for (wanted, expected) in [(300, 300), (5, *Settings::TREE_WIDTH.start())] {
        let width = fixture.window(cx, |_, cx| {
            settings::set_tree_width(wanted, cx);
            settings::tree_width(cx)
        });
        assert_eq!(width, expected);
    }
    assert_eq!(fixture.saved(cx).tree_width, *Settings::TREE_WIDTH.start());
}

//! The window while its data is read, and without it.

use std::sync::mpsc::channel;

use gpui_kit::component::ActiveTheme as _;
use mrx_store::{FailingDisk, NoProtector, Settings, ThemeChoice, save_settings};

use super::fixture::{open_folder, open_with};
use super::*;
use crate::settings;

#[gpui_kit::test]
async fn nothing_connects_before_the_data_is_read(cx: &mut TestAppContext) {
    let (go_on, wait) = channel();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_owned();
    let start = open_with(folder.clone(), move || {
        let _ = wait.recv();
        mrx_store::open(&folder, Arc::new(NoProtector))
    });
    let fixture = Fixture::open(dir, start, cx).await;
    let texts = fixture.texts(cx);
    assert!(texts.contains("Reading your data"), "{texts}");
    let folder = fixture.dir.path().to_str().unwrap();
    assert!(texts.contains(folder), "{texts}");
    assert!(!fixture.has("connect", cx) && !fixture.has("address", cx));

    go_on.send(()).unwrap();
    fixture.wait_for_an_answer(cx);
    assert_eq!(fixture.unusable(cx), None);
    let (_server, port) = silent_server();
    // The field has the keyboard, and then the one of the user in the dialog.
    let address = format!("127.0.0.1:{port}");
    fixture.window(cx, |window, cx| window.input(&address, cx));
    fixture.press("enter", cx);
    fixture.window(cx, |window, cx| window.input("admin", cx));
    crate::double_click::let_time_pass();
    fixture.press("enter", cx);
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 1);
}

/// Until the file is read, the default settings count, and they must not replace it.
#[gpui_kit::test]
async fn settings_of_a_slow_disk_come_later(cx: &mut TestAppContext) {
    let (go_on, wait) = channel();
    let dir = tempfile::tempdir().unwrap();
    let saved = Settings {
        theme: ThemeChoice::Light,
        scrollback: 500,
        ..Settings::default()
    };
    save_settings(dir.path(), &saved).unwrap();
    let before = super::files::files(dir.path());
    let folder = dir.path().to_owned();
    let start = open_with(folder.clone(), move || {
        let _ = wait.recv();
        mrx_store::open(&folder, Arc::new(NoProtector))
    });
    let fixture = Fixture::open(dir, start, cx).await;
    fixture.window(cx, |_, cx| {
        assert!(cx.theme().mode.is_dark());
        settings::save(cx);
    });
    go_on.send(()).unwrap();
    fixture.wait_for_an_answer(cx);
    fixture.window(cx, |_, cx| {
        assert!(!cx.theme().mode.is_dark());
        assert_eq!(settings::current(cx).scrollback, 500);
    });
    assert!(super::files::files(fixture.dir.path()) == before);
}

#[gpui_kit::test]
async fn a_bad_key_in_the_list_stops_connections(cx: &mut TestAppContext) {
    let known = r#"{"version":1,"hosts":[{"host":"HOST","port":22,"key":"ssh-ed25519 AAAA"}]}"#
        .replace("HOST", "web\u{202e}10-\u{200b}");
    let fixture = Fixture::with_store(Some(&known), cx).await;
    let path = fixture.dir.path().join("known_hosts.json");
    let shown = fixture.unusable(cx).unwrap();
    assert!(shown.contains("no valid key for"), "{shown}");
    // The name comes from a file that somebody else can have written.
    assert!(
        shown.contains("web\u{fffd}10-\u{fffd}, port 22"),
        "{shown:?}"
    );
    assert!(shown.contains(path.to_str().unwrap()), "{shown}");
    assert!(fixture.texts(cx).contains(&shown));
    fixture.type_into("address", "admin@127.0.0.1", cx);
    fixture.click("connect", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), known);
}

/// The disk was so slow that the window came first.
#[gpui_kit::test]
async fn a_folder_that_turns_out_to_be_in_use_shows_the_other_copy(cx: &mut TestAppContext) {
    for (pid, found) in [(None, false), (Some(1), false), (Some(1), true)] {
        let dir = tempfile::tempdir().unwrap();
        let in_use = move || Err(mrx_store::OpenError::InUse { pid });
        let (mut start, end) = open_with(dir.path().to_owned(), in_use);
        start.show_copy = match found {
            true => |pid| pid == 1,
            false => |_| false,
        };
        let fixture = Fixture::open(dir, (start, end), cx).await;
        if found {
            let start = Instant::now();
            while !fixture.is_gone(cx) {
                assert!(start.elapsed() < Duration::from_secs(20), "it stays");
            }
            continue;
        }
        fixture.wait_for_an_answer(cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(strings::DATA_FOLDER_IN_USE), "{texts}");
        assert!(!fixture.has("connect", cx));
        fixture.press("enter", cx);
        assert!(fixture.is_gone(cx));
    }
}

/// The other copy has ended meanwhile.
#[gpui_kit::test]
async fn a_folder_can_be_opened_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let other = mrx_store::open(dir.path(), Arc::new(NoProtector)).unwrap();
    let start = open_folder(dir.path().into());
    let fixture = Fixture::open(dir, start, cx).await;
    fixture.wait_for_an_answer(cx);
    assert!(!fixture.is_open(cx));
    drop(other);
    fixture.choose("open-again", cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.is_open(cx));
}

/// The answer has failed, but meanwhile nothing is wrong with the folder any more.
#[gpui_kit::test]
async fn a_failed_answer_is_shown_although_the_folder_opens(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let good = br#"{"version":1,"hosts":[]}"#.to_vec();
    let broken = [
        ("known_hosts.json", b"{ damaged".to_vec()),
        ("known_hosts.json.bak", good),
    ];
    let mut disks = vec![
        FailingDisk::new::<String>([]),
        FailingDisk::new(broken).stop_after(0),
    ];
    let start = open_with(dir.path().into(), move || {
        let disk = disks.pop().expect("opened too often");
        mrx_store::open_on(Box::new(disk), Arc::new(NoProtector))
    });
    let fixture = Fixture::open(dir, start, cx).await;
    fixture.wait_for_an_answer(cx);
    fixture.choose("use-copy", cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.is_open(cx));
    let texts = fixture.texts(cx);
    assert!(texts.contains("That did not work: "), "{texts}");
    fixture.click("note-read", cx);
    let texts = fixture.texts(cx);
    assert!(!texts.contains("That did not work: "), "{texts}");
}

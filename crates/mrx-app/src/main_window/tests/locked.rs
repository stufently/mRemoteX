//! The master password.

use gpui_kit::VisualTestContext;
use mrx_store::Warning;

use super::files::{MASTER, NAMES, files, vault};
use super::*;
use crate::unlock::StartScreen;

fn assert_nothing_shown(fixture: &Fixture, cx: &mut TestAppContext) {
    let title = VisualTestContext::from_window(fixture.window, cx).window_title();
    let texts = format!("{}\n{title:?}", fixture.texts(cx));
    for name in NAMES {
        assert!(!texts.contains(name), "{texts}");
    }
    for id in ["connect", "address", "tabs", "load-test"] {
        assert!(!fixture.has(id, cx), "{id}");
    }
    assert!(!fixture.is_open(cx));
    assert!(fixture.main.read_with(cx, |main, _| main.tabs.len()) == 0);
}

#[gpui_kit::test]
async fn locked_window_shows_nothing_of_the_data(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(vault(), cx).await;
    assert_nothing_shown(&fixture, cx);
    assert!(fixture.texts(cx).contains(strings::MASTER_PASSWORD));
    fixture.enter("wrong password", cx);
    assert_nothing_shown(&fixture, cx);
    fixture.wait_for_an_answer(cx);
    assert_nothing_shown(&fixture, cx);

    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    assert_eq!(fixture.servers(cx), 1);
    assert!(fixture.has("connect", cx) && !fixture.has("master-password", cx));
    assert_eq!(fixture.unusable(cx), None);
}

fn password_len(fixture: &Fixture, cx: &TestAppContext) -> usize {
    let unlock = fixture.unlock_view(cx);
    unlock.read_with(cx, |unlock, cx| unlock.password_len(cx))
}

#[gpui_kit::test]
async fn wrong_password_keeps_the_window_and_clears_the_field(cx: &mut TestAppContext) {
    let dir = vault();
    let before = files(dir.path());
    let fixture = Fixture::with_folder(dir, cx).await;
    // Undo works in this field, so the password must not stay in its history.
    fixture.window(cx, |window, cx| window.input("typed", cx));
    fixture.press("ctrl-z", cx);
    assert_eq!(password_len(&fixture, cx), 0);
    // The field has the keyboard from the start and again after a mistake.
    for _ in 0..2 {
        fixture.window(cx, |window, cx| window.input("wrong password", cx));
        assert_eq!(password_len(&fixture, cx), 14);
        fixture.press("enter", cx);
        assert_eq!(password_len(&fixture, cx), 0, "at once");
        fixture.press("ctrl-z", cx);
        assert_eq!(password_len(&fixture, cx), 0, "undo brings it back");
        fixture.wait_for_an_answer(cx);
        fixture.press("ctrl-z", cx);
        assert_eq!(password_len(&fixture, cx), 0, "undo brings it back later");
        let texts = fixture.texts(cx);
        assert!(texts.contains(strings::WRONG_PASSWORD), "{texts}");
    }
    assert_eq!(files(fixture.dir.path()), before);
}

/// The check takes seconds, and each one 128 MiB.
#[gpui_kit::test]
async fn enter_unlocks_once(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(vault(), cx).await;
    fixture.press("enter", cx);
    assert_eq!(jobs.passwords().len(), 0, "nothing is no password");
    fixture.enter(MASTER, cx);
    fixture.press("enter", cx);
    let unlock = fixture.unlock_view(cx);
    fixture.window(cx, |window, cx| {
        unlock.update(cx, |unlock, cx| {
            // As if the field had taken more letters meanwhile.
            unlock.type_password("another password", window, cx);
            unlock.unlock(window, cx);
        });
    });
    fixture.click("unlock", cx);
    let busy = unlock.read_with(cx, |unlock, _| {
        matches!(unlock.screen, StartScreen::Locked { busy: true, .. })
    });
    assert!(busy);
    assert_eq!(jobs.passwords(), [MASTER]);
    // The thread still checks the password.
    assert!(fixture.close(cx));
}

#[gpui_kit::test]
async fn what_the_vault_has_to_say_is_shown(cx: &mut TestAppContext) {
    let dir = vault();
    // It cannot be deleted: there is something in it.
    let left = dir.path().join("vault.mrx.bak.new");
    std::fs::create_dir(&left).unwrap();
    std::fs::write(left.join("file"), "").unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    let warnings = fixture
        .workspace(cx)
        .unwrap()
        .read_with(cx, |workspace, _| workspace.warnings.clone());
    let expected = Warning::NotDeleted("vault.mrx.bak.new".into());
    assert!(warnings.contains(&expected), "{warnings:?}");
    let texts = fixture.texts(cx);
    assert!(texts.contains("vault.mrx.bak.new is left"), "{texts}");
}

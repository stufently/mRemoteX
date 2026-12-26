//! A damaged vault, open files next to one, and a new start without the password.

use std::fs;
use std::path::Path;

use super::files::{MASTER, conflict, files, vault, vault_with};
use super::problems::{assert_choices, assert_default_is_close};
use super::*;

fn exists(dir: &Path, start: &str) -> bool {
    files(dir).keys().any(|name| name.starts_with(start))
}

async fn unlock_conflict(cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::with_folder(conflict(), cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &["use-open-files", "use-vault"], cx);
    fixture
}

#[gpui_kit::test]
async fn conflict_closes_without_changes(cx: &mut TestAppContext) {
    let before = files(conflict().path()).into_keys().collect::<Vec<_>>();
    let fixture = unlock_conflict(cx).await;
    let names = files(fixture.dir.path()).into_keys().collect::<Vec<_>>();
    assert_eq!(names, before);
    let texts = fixture.texts(cx);
    assert!(texts.contains("connections.json, changed: "), "{texts}");
    assert_default_is_close(&fixture, cx);
}

#[gpui_kit::test]
async fn a_conflict_ends_with_the_chosen_side(cx: &mut TestAppContext) {
    for (choice, open_files_stay) in [("use-open-files", true), ("use-vault", false)] {
        let fixture = unlock_conflict(cx).await;
        fixture.choose(choice, cx);
        fixture.wait_for_an_answer(cx);
        assert_eq!(fixture.servers(cx), 1);
        let dir = fixture.dir.path();
        assert_eq!(dir.join("connections.json").exists(), open_files_stay);
        assert_eq!(dir.join("vault.mrx").exists(), !open_files_stay);
        let put_away = match open_files_stay {
            true => "vault.mrx.outside-",
            false => "connections.json.outside-",
        };
        assert!(exists(dir, put_away), "{:?}", files(dir).keys());
    }
}

#[gpui_kit::test]
async fn start_over_names_what_it_deletes(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(conflict(), cx).await;
    let dir = fixture.dir.path().to_owned();
    let before = files(&dir);
    fixture.click("forgot", cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &["delete-and-start-over"], cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("connections.json, changed: "), "{texts}");
    assert!(!texts.contains("known_hosts.json, changed: "), "{texts}");
    // The default is Cancel, back to the password.
    fixture.press("enter", cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.has("master-password", cx));
    assert_eq!(files(&dir), before);

    // A file that comes after the list was shown is not deleted without a word.
    fixture.click("forgot", cx);
    fixture.wait_for_an_answer(cx);
    fs::write(dir.join("known_hosts.json"), r#"{"version":1,"hosts":[]}"#).unwrap();
    fixture.choose("delete-and-start-over", cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &["delete-and-start-over"], cx);
    let texts = fixture.texts(cx);
    assert!(
        texts.contains("have changed since the list was shown"),
        "{texts}"
    );
    assert!(texts.contains("known_hosts.json, changed: "), "{texts}");
    assert!(dir.join("connections.json").exists() && dir.join("known_hosts.json").exists());

    fixture.choose("delete-and-start-over", cx);
    fixture.wait_for_an_answer(cx);
    assert_eq!(fixture.servers(cx), 0);
    assert!(!dir.join("connections.json").exists() && !dir.join("vault.mrx").exists());
    assert!(
        exists(&dir, "vault.mrx.locked-"),
        "{:?}",
        files(&dir).keys()
    );
}

#[gpui_kit::test]
async fn damaged_vault_offers_no_start_without_it(cx: &mut TestAppContext) {
    for has_copy in [false, true] {
        let dir = vault();
        let (file, copy) = (
            dir.path().join("vault.mrx"),
            dir.path().join("vault.mrx.bak"),
        );
        if has_copy {
            fs::copy(&file, &copy).unwrap();
        } else if copy.exists() {
            fs::remove_file(&copy).unwrap();
        }
        fs::write(&file, "{ damaged").unwrap();
        let fixture = Fixture::with_folder(dir, cx).await;
        let choices = match has_copy {
            true => &["use-copy", "start-over"][..],
            false => &["start-over"],
        };
        assert_choices(&fixture, choices, cx);
        if has_copy {
            fixture.choose("use-copy", cx);
            fixture.wait_for_an_answer(cx);
            fixture.enter(MASTER, cx);
            fixture.wait_for_an_answer(cx);
            assert_eq!(fixture.servers(cx), 1);
        } else {
            assert_default_is_close(&fixture, cx);
        }
    }
}

/// Only the right password shows that nobody can read what is in the vault.
#[gpui_kit::test]
async fn a_vault_with_unreadable_data_is_a_question(cx: &mut TestAppContext) {
    let dir = vault();
    let bad = vault_with(b"{ damaged");
    fs::write(dir.path().join("vault.mrx"), bad).unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.has("start-over", cx) && !fixture.has("start-without", cx));
    let texts = fixture.texts(cx);
    assert!(
        texts.contains("vault.mrx, your encrypted data, is damaged"),
        "{texts}"
    );
    assert_default_is_close(&fixture, cx);
}

/// Not an error of the disk: this program would delete it with "Start over".
#[gpui_kit::test]
async fn a_newer_open_file_stops_the_choice(cx: &mut TestAppContext) {
    let dir = conflict();
    fs::write(dir.path().join("connections.json"), r#"{"version":7}"#).unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    fixture.choose("use-open-files", cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &[], cx);
    let texts = fixture.texts(cx);
    for part in ["connections.json", "newer version", "format 7"] {
        assert!(texts.contains(part), "{part}: {texts}");
    }
    assert_default_is_close(&fixture, cx);
}

#[gpui_kit::test]
async fn start_over_mentions_unfinished_files(cx: &mut TestAppContext) {
    let dir = vault();
    let left = ["connections.json.new", "known_hosts.json.bak.new"];
    let left = left.map(|name| dir.path().join(name));
    for name in &left {
        fs::write(name, "{ half").unwrap();
    }
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.click("forgot", cx);
    fixture.wait_for_an_answer(cx);
    let texts = fixture.texts(cx);
    assert!(!texts.contains("No file is deleted"), "{texts}");
    assert!(texts.contains("Unfinished files"), "{texts}");
    fixture.choose("delete-and-start-over", cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.is_open(cx));
    assert!(left.iter().all(|name| !name.exists()));
}

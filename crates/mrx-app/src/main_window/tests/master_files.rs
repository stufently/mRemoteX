//! Files that a change of the master password would leave behind.

mod update;

use std::fs;

use super::files::{MASTER, files, folder, vault};
use super::*;
use crate::settings::Kind;

const NEW: &str = "another long password";

impl Fixture {
    fn put(&self, name: &str) {
        fs::write(self.dir.path().join(name), "old").unwrap();
    }

    fn there(&self, name: &str) -> bool {
        self.dir.path().join(name).exists()
    }
}

#[gpui_kit::test]
async fn turning_on_names_extra_files(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    let (readable, encrypted) = ("connections.json.outside-1", "secrets.mrx.outside-1");
    fixture.put(readable);
    fixture.put(encrypted);
    // A list of its own: the agreement is for both.
    let old = "vault.mrx.v1";
    fixture.put(old);
    fixture.put("notes.txt");
    let before = files(fixture.dir.path());

    fixture.master(Kind::TurnOn, cx);
    let texts = fixture.texts(cx);
    for expected in [
        readable,
        old,
        encrypted,
        strings::READABLE_FILES,
        strings::ENCRYPTED_BY_WINDOWS,
        "Delete these files and continue",
        "Cancel",
    ] {
        assert!(texts.contains(expected), "{expected}: {texts}");
    }
    assert!(!texts.contains("notes.txt"), "{texts}");
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(files(fixture.dir.path()), before, "without consent");

    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    assert_eq!(files(fixture.dir.path()), before, "not before the password");
    // It comes after the list, so nobody has agreed to it.
    let late = "known_hosts.json.outside-2";
    fixture.put(late);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(!fixture.is_on(cx) && fixture.there(late) && fixture.there(readable));
    let texts = fixture.texts(cx);
    for expected in [strings::FILES_HAVE_CHANGED, late, readable] {
        assert!(texts.contains(expected), "{expected}: {texts}");
    }
    fixture.click("master-go-on", cx);
    assert!(!fixture.has("master-new", cx), "the click came too early");
    fixture.choose("master-go-on", cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx) && !fixture.there(late) && !fixture.there(readable));
    assert!(!fixture.there(old));
    assert!(fixture.there(encrypted) && fixture.there("notes.txt"));
}

/// Without a list of readable files, too.
#[gpui_kit::test]
async fn turning_on_names_a_vault_from_before_an_update(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    let (old, encrypted) = ("vault.mrx.v1", "vault.mrx.outside-1");
    fixture.put(old);
    fixture.put(encrypted);
    fixture.master(Kind::TurnOn, cx);
    let texts = fixture.texts(cx);
    for expected in [old, strings::OLD_VAULTS, strings::DELETE_AND_GO_ON] {
        assert!(texts.contains(expected), "{expected}: {texts}");
    }
    assert!(!texts.contains(encrypted) && !texts.contains(strings::READABLE_FILES));
    fixture.agree(cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx) && !fixture.there(old) && fixture.there(encrypted));
}

#[gpui_kit::test]
async fn changing_names_files_with_older_passwords(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(vault(), cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    let older = "vault.mrx.locked-1";
    let vault = fs::read(fixture.dir.path().join("vault.mrx")).unwrap();
    fs::write(fixture.dir.path().join(older), vault).unwrap();
    let before = files(fixture.dir.path());

    fixture.master(Kind::Change, cx);
    let texts = fixture.texts(cx);
    for expected in [
        older,
        strings::OLDER_PASSWORD_FILES,
        strings::DELETE_AND_GO_ON,
    ] {
        assert!(texts.contains(expected), "{expected}: {texts}");
    }
    assert!(!texts.contains(strings::LOSS_WARNING), "{texts}");
    assert!(!fixture.has("master-old", cx));
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(files(fixture.dir.path()), before, "without consent");

    fixture.master(Kind::Change, cx);
    fixture.choose("master-go-on", cx);
    fixture.type_into("master-old", MASTER, cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(!fixture.has("master-submit", cx) && !fixture.there(older));
    assert_ne!(files(fixture.dir.path())["vault.mrx"], before["vault.mrx"]);
}

/// The file is not what this program has written. The window has the way on.
#[gpui_kit::test]
async fn files_from_outside_stop_the_change(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    let theirs = r#"{"version":1,"nodes":[]}"#;
    std::fs::write(fixture.dir.path().join("connections.json"), theirs).unwrap();
    let before = files(fixture.dir.path());
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(!fixture.is_on(cx) && !fixture.has_dialog(cx));
    assert_eq!(files(fixture.dir.path()), before);
    let texts = fixture.texts(cx);
    assert!(
        texts.contains("The master password was not changed"),
        "{texts}"
    );
    assert!(fixture.has("restart", cx) && fixture.has("keep-mine", cx));
}

/// U+202E turns the rest of the line around, and U+200B is not to be seen.
#[gpui_kit::test]
async fn a_name_cannot_hide_what_is_deleted(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    let name = "connections.json.outside-\u{202e}1\u{200b}2";
    fixture.put(name);
    fixture.master(Kind::TurnOn, cx);
    let texts = fixture.texts(cx);
    let shown = "connections.json.outside-\u{fffd}1\u{fffd}2, changed";
    assert!(texts.contains(shown), "{texts:?}");
    fixture.agree(cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx) && !fixture.there(name), "the real name");
}

#[test]
fn warnings_show_strange_names() {
    use mrx_store::Warning;
    for warning in [
        Warning::NotDeleted,
        Warning::OpenFileLeft,
        Warning::OldPasswordLeft,
        Warning::LinkRemoved,
    ] {
        let text = strings::warning(&warning("vault.mrx.\u{202e}1".into()));
        assert!(text.contains("vault.mrx.\u{fffd}1"), "{text:?}");
    }
}

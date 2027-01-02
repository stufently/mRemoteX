//! The dialogs of the master password.

use super::files::{MASTER, files, folder, vault};
use super::*;
use crate::settings::{self, Kind, MasterDialog};

const NEW: &str = "another long password";

impl Fixture {
    /// Opens the dialog and waits until it knows the files.
    pub fn master(&self, kind: Kind, cx: &mut TestAppContext) -> Entity<MasterDialog> {
        let workspace = self.workspace(cx).unwrap();
        let open =
            |window: &mut Window, cx: &mut App| settings::open_master(kind, workspace, window, cx);
        let dialog = self.window(cx, open);
        let start = Instant::now();
        while !self.has("master-go-on", cx) && !self.has("master-submit", cx) {
            assert!(start.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
        dialog
    }

    pub fn wait_for_the_change(&self, cx: &mut TestAppContext) {
        let workspace = self.workspace(cx).unwrap();
        let start = Instant::now();
        cx.run_until_parked();
        while workspace.read_with(cx, |workspace, _| workspace.is_changing_master()) {
            assert!(start.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
        self.frame(cx);
    }

    pub fn is_on(&self, cx: &TestAppContext) -> bool {
        let workspace = self.workspace(cx).unwrap();
        workspace.read_with(cx, |workspace, _| workspace.has_master_password())
    }

    pub fn typed(&self, dialog: &Entity<MasterDialog>, cx: &TestAppContext) -> usize {
        dialog.read_with(cx, |dialog, cx| dialog.typed(cx))
    }

    pub fn agree(&self, cx: &mut TestAppContext) {
        self.click("understood", cx);
        self.choose("master-go-on", cx);
    }
}

#[gpui_kit::test]
async fn turning_on_warns_about_loss_first(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    let before = files(fixture.dir.path());
    // In a lower window a person has to scroll to it.
    cx.simulate_window_resize(fixture.window, size(px(1480.), px(1100.)));
    fixture.click("settings", cx);
    fixture.click("master-set", cx);
    let start = Instant::now();
    while !fixture.has("understood", cx) {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
    }
    let texts = fixture.texts(cx);
    let loss = "If you forget it, the server list and all passwords are lost. Nobody can \
        restore them.";
    assert!(texts.contains(loss), "{texts}");
    assert!(texts.contains("Backup copies"), "{texts}");
    assert!(texts.contains("I understand"), "{texts}");
    assert!(!fixture.has("master-new", cx));
    // Without the check box there is no way on.
    fixture.choose("master-go-on", cx);
    assert!(!fixture.has("master-new", cx));
    // The button that changes nothing has the keyboard.
    fixture.press("enter", cx);
    assert!(!fixture.has("understood", cx) && !fixture.has_dialog(cx));

    fixture.master(Kind::TurnOn, cx);
    fixture.click("understood", cx);
    fixture.click("master-go-on", cx);
    assert!(!fixture.has("master-new", cx), "the click came too early");
    fixture.choose("master-go-on", cx);
    assert!(fixture.has("master-new", cx) && fixture.has("master-again", cx));
    assert_eq!(files(fixture.dir.path()), before);
}

#[gpui_kit::test]
async fn master_dialog_needs_two_equal_passwords(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    let before = files(fixture.dir.path());
    let dialog = fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    for (new, again, expected) in [
        (
            NEW,
            "another long passwore",
            Some(strings::PASSWORDS_DIFFER),
        ),
        ("short", "short", Some("at least 8 characters")),
        (NEW, "", None),
    ] {
        fixture.type_into("master-new", new, cx);
        fixture.type_into("master-again", again, cx);
        fixture.press("enter", cx);
        fixture.wait_for_the_change(cx);
        if let Some(expected) = expected {
            let texts = fixture.texts(cx);
            assert!(texts.contains(expected), "{texts}");
            assert_eq!(fixture.typed(&dialog, cx), 0, "after an error");
        }
        assert!(!fixture.is_on(cx));
        assert!(files(fixture.dir.path()) == before);
    }
    // The first of them is still there from the last round.
    fixture.type_into("master-again", NEW, cx);
    fixture.click("master-submit", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx) && !fixture.has("master-submit", cx));
    assert!(files(fixture.dir.path()).contains_key("vault.mrx"));
    assert_eq!(fixture.typed(&dialog, cx), 0);
}

#[gpui_kit::test]
async fn a_password_is_changed_and_removed(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(vault(), cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    fixture.master(Kind::Change, cx);
    for (old, new, expected) in [
        ("a wrong password", NEW, strings::WRONG_PASSWORD),
        (MASTER, MASTER, "the same as the current one"),
        (MASTER, "short", "at least 8 characters"),
    ] {
        fixture.type_into("master-old", old, cx);
        fixture.type_into("master-new", new, cx);
        fixture.type_into("master-again", new, cx);
        fixture.press("enter", cx);
        fixture.wait_for_the_change(cx);
        let texts = fixture.texts(cx);
        assert!(texts.contains(expected), "{texts}");
        assert!(fixture.is_on(cx));
    }
    fixture.type_into("master-old", MASTER, cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx) && !fixture.has("master-submit", cx));

    fixture.master(Kind::TurnOff, cx);
    for (password, is_on) in [(MASTER, true), (NEW, false)] {
        fixture.type_into("master-old", password, cx);
        fixture.press("enter", cx);
        fixture.wait_for_the_change(cx);
        assert_eq!(fixture.is_on(cx), is_on);
        assert_eq!(fixture.has("master-submit", cx), is_on);
    }
    let files = files(fixture.dir.path());
    assert!(files.contains_key("connections.json") && !files.contains_key("vault.mrx"));
}

#[gpui_kit::test]
async fn closing_the_dialog_forgets_the_passwords(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(vault(), cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    for by_key in [true, false] {
        let dialog = fixture.master(Kind::Change, cx);
        for id in ["master-old", "master-new", "master-again"] {
            fixture.type_into(id, NEW, cx);
        }
        assert_eq!(fixture.typed(&dialog, cx), NEW.len() * 3);
        match by_key {
            true => fixture.press("escape", cx),
            false => fixture.click("master-cancel", cx),
        }
        assert!(!fixture.has("master-submit", cx) && !fixture.has_dialog(cx));
        assert_eq!(fixture.typed(&dialog, cx), 0);
    }
}

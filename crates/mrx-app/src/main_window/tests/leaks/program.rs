//! The program that the test starts: one window after another, with the password in use.

use std::collections::BTreeMap;

use mrx_core::{Command, SecretKind};

use super::super::files::files;
use super::super::*;
use super::server::Server;
use super::window::{keep, kept_folder, open_folder, texts, wait_for};
use super::{
    OPEN, SECRET, VAULT, damage, dropped, import, import_files, imported, server_copies, sessions,
    tell, tmux,
};
use crate::clipboard::tests::wait;
use crate::fatal::install_panic_hook;
use crate::password_clipboard::CopyError;
use crate::password_clipboard::tests::FakeClipboard;
use crate::settings::{self, Kind};
use crate::test_program::is_started_by_a_test;

// An assertion here must not print what it compares. The hook hides the texts of panics.
#[gpui_kit::test]
#[ignore = "no_secret_leaves_the_program starts it"]
async fn a_program_with_a_password(cx: &mut TestAppContext) {
    if !is_started_by_a_test() {
        return;
    }
    // On Windows each message is a box that waits for its button.
    #[cfg(windows)]
    crate::start_tests::close_all_messages();
    install_panic_hook();
    let (good, bad) = (Server::start(true), Server::start(false));
    let clipboard = FakeClipboard::install(cx);
    let fixture = open_folder(kept_folder(OPEN), cx).await;
    fixture.make_tall(cx);
    log_in(&fixture, &good, cx);
    tmux::list(&fixture, cx);
    be_refused(&fixture, &bad, cx);
    tmux::create(&fixture, &good, cx);
    tmux::run(&fixture, &good, cx);
    copy(&fixture, &clipboard, cx);
    server_copies::run(&fixture, cx);
    dropped::run(&fixture, cx);
    import::run();
    import_files::run(&fixture, cx);
    fail_to_save(&fixture, cx);
    fixture.window(cx, |_, cx| settings::change(cx, |now| now.scrollback = 500));
    texts("settings", &fixture, cx);
    let runtime = fixture.main.read_with(cx, |main, _| main.runtime.clone());
    sessions::run(&good, &bad, &runtime, &fixture.keys(cx));
    let server = fixture.document(cx, |all| all.tree.find("web-01")[0]);
    sessions::remembered(server);
    texts("panic", &fixture, cx);

    let dir = fixture.quit(cx);
    assert!(clipboard.text().is_none());
    use_a_master_password(&files(dir.path()), cx).await;
    imported::run(cx).await;
    damage::run(cx).await;
}

fn log_in(fixture: &Fixture, server: &Server, cx: &mut TestAppContext) {
    let id = fixture.here(None, "web-01", server.port, cx);
    fixture.save_password(id, SECRET, cx);
    fixture.double_click_row("web-01", cx);
    wait_for("no key", fixture, cx, |cx| fixture.has("key-trust", cx));
    texts("login", fixture, cx);
    fixture.choose("key-trust", cx);
    wait_for("no login", fixture, cx, |cx| {
        fixture.state(0, cx) == "connected"
    });
    texts("login", fixture, cx);
    assert_eq!(server.received(), 1);
    fixture.select("web-01", cx);
    texts("login", fixture, cx);
}

/// The saved password is wrong, and so are those that the user types.
fn be_refused(fixture: &Fixture, server: &Server, cx: &mut TestAppContext) {
    let id = fixture.here(None, "web-02", server.port, cx);
    fixture.save_password(id, SECRET, cx);
    fixture.double_click_row("web-02", cx);
    wait_for("no key", fixture, cx, |cx| fixture.has("key-trust", cx));
    fixture.choose("key-trust", cx);
    let is_over = |cx: &mut TestAppContext| fixture.state(1, cx) == "ended";
    let mut typed = 0;
    loop {
        wait_for("no question", fixture, cx, |cx| {
            is_over(cx) || fixture.has("login-answer", cx)
        });
        if is_over(cx) {
            break;
        }
        fixture.type_into("login-answer", SECRET, cx);
        fixture.click("login-save", cx);
        let shown = texts("refused", fixture, cx);
        assert!(shown.contains(strings::WRONG_LAST_PASSWORD));
        fixture.choose("login-submit", cx);
        typed += 1;
        // The next question must not be taken for this one.
        wait_for("nothing sent", fixture, cx, |_| server.received() > 0);
        wait_for("no answer", fixture, cx, |cx| {
            is_over(cx) || fixture.has("login-answer", cx)
        });
    }
    assert!(typed > 0, "nobody was asked");
    let shown = texts("refused", fixture, cx);
    assert!(shown.contains("the server refused the login"));
}

fn copy(fixture: &Fixture, clipboard: &FakeClipboard, cx: &mut TestAppContext) {
    let copy = |cx: &mut TestAppContext| {
        fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
        texts("copy", fixture, cx);
        fixture.choose("copy-agree", cx);
    };
    clipboard.set_busy(true);
    copy(cx);
    wait(1500, cx);
    assert_eq!(fixture.notices(cx), 1);
    texts("copy", fixture, cx);
    assert!(clipboard.text().is_none());
    clipboard.set_busy(false);
    copy(cx);
    assert!(clipboard.text().is_some_and(|text| text == SECRET));
    texts("copy", fixture, cx);
    for error in [
        CopyError::NothingSaved,
        CopyError::Busy,
        CopyError::Changed,
        CopyError::Failed,
    ] {
        tell("copy", format!("{error:?}"));
    }
}

/// The tree cannot be written after its new password.
fn fail_to_save(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.wait_until_saved(cx);
    let in_the_way = fixture.dir.path().join("connections.json.new");
    std::fs::create_dir(&in_the_way).unwrap();
    let id = fixture.folder(None, "Prod", cx);
    fixture.save_password(id, SECRET, cx);
    // Of both changes, or the button does nothing.
    let workspace = fixture.workspace(cx).unwrap();
    wait_for("still saving", fixture, cx, |cx| {
        workspace.read_with(cx, |workspace, _| !workspace.is_saving())
    });
    let shown = texts("not saved", fixture, cx);
    assert!(shown.contains("Changes are not saved: "));
    let reason = workspace.read_with(cx, |workspace, _| workspace.unsaved().cloned());
    tell("not saved", reason.expect("no reason"));
    std::fs::remove_dir(in_the_way).unwrap();
    keep(OPEN, &files(fixture.dir.path()));
    // The notice about the clipboard lies over the button.
    wait(6000, cx);
    assert_eq!(fixture.notices(cx), 0);
    fixture.click("save-again", cx);
    fixture.wait_until_saved(cx);
    assert!(!fixture.has("save-again", cx));
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert!(saved.is_some_and(|saved| saved == SECRET));
}

/// The same data at the next start, in another folder. The master password is the same one.
async fn use_a_master_password(data: &BTreeMap<String, Vec<u8>>, cx: &mut TestAppContext) {
    let fixture = open_folder(keep(VAULT, data), cx).await;
    let id = fixture.document(cx, |all| all.tree.find("web-01")[0]);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert!(saved.is_some_and(|saved| saved == SECRET));
    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    fixture.type_into("master-new", SECRET, cx);
    fixture.type_into("master-again", "another password", cx);
    texts("master", &fixture, cx);
    fixture.press("enter", cx);
    let shown = texts("master", &fixture, cx);
    assert!(shown.contains(strings::PASSWORDS_DIFFER));
    fixture.type_into("master-new", SECRET, cx);
    fixture.type_into("master-again", SECRET, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(fixture.is_on(cx));
    texts("master", &fixture, cx);
    let name = "renamed".to_owned();
    fixture.run(Command::Rename { id, name }, cx);
    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);

    let fixture = open_folder(dir, cx).await;
    texts("master", &fixture, cx);
    fixture.enter(SECRET, cx);
    fixture.wait_for_an_answer(cx);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert!(saved.is_some_and(|saved| saved == SECRET));
    fixture.quit(cx);
}

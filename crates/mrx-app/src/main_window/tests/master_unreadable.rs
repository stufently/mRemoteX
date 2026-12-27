//! A file that cannot be read. Nobody can agree to delete it, so the question says what to do.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_file as symlink;

use super::files::{MASTER, folder, vault};
use super::problems::assert_choices;
use super::*;
use crate::settings::Kind;

fn line(name: &str) -> String {
    format!("{name}, {}", strings::CANNOT_BE_READ)
}

#[gpui_kit::test]
async fn a_file_that_cannot_be_read_stops_the_dialog(cx: &mut TestAppContext) {
    for (kind, name, other) in [
        (Kind::TurnOn, "connections.json.outside-1", "vault.mrx.v1"),
        (Kind::TurnOn, "vault.mrx.v1", "connections.json.outside-1"),
        (Kind::Change, "vault.mrx.locked-1", "vault.mrx.locked-2"),
    ] {
        let dir = match kind {
            Kind::TurnOn => folder(),
            _ => vault(),
        };
        let fixture = Fixture::with_folder(dir, cx).await;
        if kind == Kind::Change {
            fixture.enter(MASTER, cx);
            fixture.wait_for_an_answer(cx);
        }
        let path = fixture.dir.path().join(name);
        symlink("nowhere", &path).unwrap();
        fs::write(fixture.dir.path().join(other), "old").unwrap();
        let agree = |cx: &mut TestAppContext| match kind {
            Kind::TurnOn => fixture.agree(cx),
            _ => fixture.choose("master-go-on", cx),
        };
        fixture.master(kind, cx);
        let texts = fixture.texts(cx);
        for expected in [line(name), format!("{other}, changed: ")] {
            assert!(texts.contains(&expected), "{expected}: {texts}");
        }
        agree(cx);
        assert!(fixture.has("master-go-on", cx), "{name}");
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx));
        assert!(path.is_symlink());

        // The way on is what the line says.
        fs::remove_file(&path).unwrap();
        fixture.master(kind, cx);
        assert!(!fixture.texts(cx).contains(name));
        agree(cx);
        assert!(fixture.has("master-new", cx), "{name}");
    }
}

#[gpui_kit::test]
async fn a_file_that_cannot_be_read_stops_the_new_start(cx: &mut TestAppContext) {
    let dir = vault();
    let (name, other) = ("session.json", "connections.json");
    let path = dir.path().join(name);
    symlink("nowhere", &path).unwrap();
    fs::write(dir.path().join(other), "old").unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.click("forgot", cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &[], cx);
    let texts = fixture.texts(cx);
    for expected in [line(name), format!("{other}, changed: ")] {
        assert!(texts.contains(&expected), "{expected}: {texts}");
    }
    fixture.press("enter", cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.has("master-password", cx) && path.is_symlink());

    fs::remove_file(&path).unwrap();
    fixture.click("forgot", cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &["delete-and-start-over"], cx);
    fixture.choose("delete-and-start-over", cx);
    fixture.wait_for_an_answer(cx);
    assert!(fixture.is_open(cx));
}

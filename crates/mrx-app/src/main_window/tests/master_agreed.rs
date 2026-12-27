//! Another program changes a file that the user has just agreed to delete.

use std::fs;

use super::files::{MASTER, folder, vault};
use super::*;
use crate::settings::Kind;

const NEW: &str = "another long password";

#[gpui_kit::test]
async fn an_agreement_counts_for_what_was_on_the_screen(cx: &mut TestAppContext) {
    for (kind, name) in [
        (Kind::TurnOn, "connections.json.outside-1"),
        (Kind::Change, "vault.mrx.locked-1"),
    ] {
        let dir = match kind {
            Kind::TurnOn => folder(),
            _ => vault(),
        };
        let path = dir.path().join(name);
        fs::write(&path, "seen").unwrap();
        let fixture = Fixture::with_folder(dir, cx).await;
        if kind == Kind::Change {
            fixture.enter(MASTER, cx);
            fixture.wait_for_an_answer(cx);
        }
        let agree = |cx: &mut TestAppContext| match kind {
            Kind::TurnOn => fixture.agree(cx),
            _ => fixture.choose("master-go-on", cx),
        };
        let submit = |cx: &mut TestAppContext| {
            if kind == Kind::Change {
                fixture.type_into("master-old", MASTER, cx);
            }
            fixture.type_into("master-new", NEW, cx);
            fixture.type_into("master-again", NEW, cx);
            fixture.press("enter", cx);
            fixture.wait_for_the_change(cx);
        };
        fixture.master(kind, cx);
        agree(cx);
        fs::write(&path, "new!").unwrap();
        submit(cx);
        assert_eq!(fs::read(&path).unwrap(), b"new!", "{name}");
        assert_eq!(fixture.is_on(cx), kind == Kind::Change);
        // The question is there again, about the new content.
        let texts = fixture.texts(cx);
        for expected in [strings::FILES_HAVE_CHANGED, name] {
            assert!(texts.contains(expected), "{expected}: {texts}");
        }
        assert!(!fixture.has("master-new", cx));
        fixture.choose("master-go-on", cx);
        submit(cx);
        assert!(!path.exists() && fixture.is_on(cx), "{name}");
    }
}

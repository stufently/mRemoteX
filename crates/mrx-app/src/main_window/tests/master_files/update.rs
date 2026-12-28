//! The copy of the vault that the first save after an update keeps.

use super::*;

/// After an update the copy opens with the password of now.
#[gpui_kit::test]
async fn changing_tells_a_copy_from_before_an_update_apart(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(vault(), cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    let (old, older) = ("vault.mrx.v2", "vault.mrx.v1");
    let locked = "vault.mrx.locked-1";
    let vault = fs::read(fixture.dir.path().join("vault.mrx")).unwrap();
    let copy = |name| fs::write(fixture.dir.path().join(name), &vault).unwrap();
    let ask = |cx: &mut TestAppContext| {
        fixture.master(Kind::Change, cx);
        fixture.texts(cx)
    };
    let of_update = "copies of the server list and the passwords from before an update. They open \
        with the master password of that time.";
    let of_others = "encrypted with the current master password or an older one.";
    copy(old);
    copy(older);
    let texts = ask(cx);
    for expected in [old, older, of_update] {
        assert!(texts.contains(expected), "{expected}: {texts}");
    }
    assert!(!texts.contains(of_others), "{texts}");
    fixture.press("enter", cx);

    copy(locked);
    let texts = ask(cx);
    for expected in [old, older, of_update, locked, of_others] {
        assert!(texts.contains(expected), "{expected}: {texts}");
    }
    // The agreement is for both lists.
    fixture.choose("master-go-on", cx);
    fixture.type_into("master-old", MASTER, cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(!fixture.has("master-submit", cx));
    assert!(![old, older, locked].iter().any(|name| fixture.there(name)));
}

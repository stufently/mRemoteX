//! A file of mRemoteNG with a password.

use super::*;

const MASTER: &str = include_str!("../../../../../mrx-import/tests/data/master.xml");
const FULL: &str = include_str!("../../../../../mrx-import/tests/data/full.xml");
/// The same without a password of a connection.
const FULL_BARE: &str = include_str!("../../../../../mrx-import/tests/data/full-bare.xml");
const PASSWORD: &str = "Test-Master-1";

fn is_field_empty(fixture: &Fixture, cx: &mut TestAppContext) -> bool {
    let import = fixture.import_window(cx).unwrap();
    import.read_with(cx, |import, cx| import.typed(cx) == 0)
}

fn try_password(fixture: &Fixture, password: &str, cx: &mut TestAppContext) {
    fixture.type_into("import-password", password, cx);
    fixture.press("enter", cx);
    assert!(is_field_empty(fixture, cx), "it stays while it is tried");
    fixture.wait_for_import(cx);
}

fn knows_key(fixture: &Fixture, cx: &mut TestAppContext) -> bool {
    let import = fixture.import_window(cx).unwrap();
    import.read_with(cx, |import, _| import.knows_key())
}

/// Without the tick nothing is left that could open the passwords. The numbers stay.
fn asks_after_the_box_was_off(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.click("import-passwords", cx);
    assert!(!knows_key(fixture, cx));
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
    fixture.does_not_show(&["With a saved password"], cx);
    assert!(!fixture.is_off("import-submit", cx));
    fixture.click("import-passwords", cx);
    assert!(fixture.has("import-password", cx) && fixture.is_off("import-submit", cx));
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
    try_password(fixture, "Test-Master-2", cx);
    fixture.shows(&[strings::WRONG_MREMOTENG_PASSWORD], cx);
    try_password(fixture, PASSWORD, cx);
    fixture.shows(&["With a saved password: 3"], cx);
    assert!(fixture.has_tick("import-passwords", cx));
}

#[gpui_kit::test]
async fn a_wrong_password_can_be_tried_again(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(MASTER, cx).await;
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
    assert!(
        !fixture.has("import-password", cx),
        "nobody has asked for passwords"
    );
    fixture.click("import-passwords", cx);
    assert!(fixture.is_off("import-submit", cx));
    for _ in 0..2 {
        try_password(&fixture, "Test-Master-2", cx);
        fixture.shows(&[strings::WRONG_MREMOTENG_PASSWORD], cx);
        assert!(fixture.is_off("import-submit", cx) && is_field_empty(&fixture, cx));
        // "Undo" has nothing to bring back.
        fixture.press("ctrl-z", cx);
        assert!(is_field_empty(&fixture, cx));
    }
    try_password(&fixture, PASSWORD, cx);
    fixture.shows(&["With a saved password: 3"], cx);
    fixture.does_not_show(&[strings::WRONG_MREMOTENG_PASSWORD], cx);
    assert!(!fixture.has("import-password", cx));
    assert!(!fixture.is_off("import-submit", cx));
    assert!(!knows_key(&fixture, cx), "it is not used any more");
    asks_after_the_box_was_off(&fixture, cx);
}

#[gpui_kit::test]
async fn a_password_that_was_not_sent_is_forgotten(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(MASTER, cx).await;
    fixture.click("import-passwords", cx);
    fixture.type_into("import-password", PASSWORD, cx);
    assert!(!is_field_empty(&fixture, cx));
    fixture.click("import-passwords", cx);
    assert!(is_field_empty(&fixture, cx));
    fixture.click("import-passwords", cx);
    fixture.type_into("import-password", PASSWORD, cx);
    fixture.type_into("import-file", "x", cx);
    assert!(is_field_empty(&fixture, cx));
}

#[gpui_kit::test]
async fn an_encrypted_file_shows_nothing_without_its_password(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(FULL, cx).await;
    fixture.shows(&[strings::FILE_IS_ENCRYPTED], cx);
    let no_preview = |cx: &mut TestAppContext| {
        assert!(!fixture.has("import-report", cx) && !fixture.has("import-passwords", cx));
        assert!(fixture.is_off("import-submit", cx));
    };
    no_preview(cx);
    try_password(&fixture, "Test-Master-2", cx);
    fixture.shows(&[strings::WRONG_MREMOTENG_PASSWORD], cx);
    no_preview(cx);
    fixture.type_into("import-password", PASSWORD, cx);
    fixture.click("import-unlock", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
    assert!(!fixture.has_tick("import-passwords", cx));
    assert!(knows_key(&fixture, cx));
    // Nobody is asked twice in a row.
    fixture.click("import-passwords", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["With a saved password: 3"], cx);
    asks_after_the_box_was_off(&fixture, cx);

    // There is nothing more to open in this one.
    fixture.name_file(&fixture.file("bare.xml", FULL_BARE), cx);
    try_password(&fixture, PASSWORD, cx);
    fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
    assert!(!fixture.has("import-passwords", cx) && !knows_key(&fixture, cx));
}

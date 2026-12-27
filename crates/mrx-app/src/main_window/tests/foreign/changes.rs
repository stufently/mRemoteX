//! What can be done with a connection of another program.

use super::*;
use crate::password_clipboard::tests::FakeClipboard;

#[gpui_kit::test]
async fn foreign_row_is_renamed_moved_and_deleted(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    let id = fixture.foreign(None, "win-01", cx);
    fixture.select(ROW, cx);
    fixture.press("f2", cx);
    assert_eq!(fixture.value_of("rename", cx), "win-01");
    fixture.window(cx, |window, cx| window.input("win-02", cx));
    fixture.press("enter", cx);
    let row = "win-02, RDP, cannot be opened";
    assert_eq!(fixture.rows(cx), ["Prod", row]);

    let (from, to) = (
        fixture.row_at(row, 0.5, cx),
        fixture.row_at("Prod", 0.5, cx),
    );
    fixture.window(cx, |window, cx| window.drag(from, to, cx));
    let parent = fixture.document(cx, |all| all.tree.get(id).unwrap().parent);
    assert_eq!(parent, Some(prod));
    fixture.double_click_row("Prod", cx);
    fixture.choose_in_menu(row, strings::DELETE, cx);
    fixture.choose("delete-agree", cx);
    assert_eq!(fixture.rows(cx), ["Prod"]);
}

#[gpui_kit::test]
async fn deleting_a_folder_counts_foreign_rows_apart(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    for name in ["web-01", "web-02"] {
        fixture.server(Some(prod), name, cx);
    }
    fixture.foreign(Some(prod), "win-01", cx);
    fixture.select("Prod", cx);
    fixture.press("delete", cx);
    let texts = fixture.texts(cx);
    assert!(
        texts.contains("2 servers, 1 other connection in it"),
        "{texts}"
    );
}

/// The user copies it for the program that can open the connection.
#[gpui_kit::test]
async fn foreign_password_can_be_copied(cx: &mut TestAppContext) {
    let clipboard = FakeClipboard::install(cx);
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    let id = fixture.foreign(Some(prod), "win-01", cx);
    fixture.double_click_row("Prod", cx);
    let has_command = |cx: &mut TestAppContext| {
        let commands = fixture.menu_of(ROW, cx);
        commands.iter().any(|label| label == strings::COPY_PASSWORD)
    };
    assert!(!has_command(cx));

    fixture.save_password(prod, "of the folder", cx);
    assert!(has_command(cx));
    fixture.choose_in_menu(ROW, strings::COPY_PASSWORD, cx);
    let texts = fixture.texts(cx);
    for part in [
        "Copy the password of \"win-01\"?",
        strings::COPY_TEXT,
        "The password comes from the folder \"Prod\".",
    ] {
        assert!(texts.contains(part), "{part}: {texts}");
    }
    fixture.choose("copy-agree", cx);
    assert_eq!(clipboard.text().as_deref(), Some("of the folder"));

    fixture.save_password(id, "its own", cx);
    fixture.choose_in_menu(ROW, strings::COPY_PASSWORD, cx);
    fixture.choose("copy-agree", cx);
    assert_eq!(clipboard.text().as_deref(), Some("its own"));
    fixture.opens_nothing("a copy of the password", cx);
}

#[gpui_kit::test]
async fn foreign_properties_have_no_login_of_ssh(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.foreign(None, "win-01", cx);
    fixture.select(ROW, cx);
    let lines = |cx: &mut TestAppContext| -> Vec<String> {
        fixture.texts(cx).lines().map(str::to_owned).collect()
    };
    let shown = lines(cx);
    for line in ["Type", "RDP", "Host", "192.0.2.30"] {
        assert!(shown.iter().any(|shown| shown == line), "{line}: {shown:?}");
    }
    assert!(
        !shown.iter().any(|line| line.starts_with("22")),
        "{shown:?}"
    );
    let port = fixture.window(cx, |window, _| {
        let port = window.find(("prop-port", 1_usize));
        port.value().map(str::to_owned)
    });
    assert_eq!(port.as_deref(), Some(strings::NOTHING_SET));
    for id in [
        "prop-name",
        "prop-description",
        "prop-port-own",
        "prop-user-own",
    ] {
        assert!(fixture.has(id, cx), "{id}");
    }
    for id in [
        "prop-host",
        "prop-type",
        "prop-auth-key",
        "prop-key-own",
        "prop-key-browse",
        "prop-command-own",
        "prop-keepalive-own",
    ] {
        assert!(!fixture.has(id, cx), "{id}");
    }

    fixture.click("prop-port-own", cx);
    fixture.type_and_leave("prop-port", "3390", cx);
    fixture.click("prop-user-own", cx);
    fixture.type_and_leave("prop-user", "admin", cx);
    let own = fixture.own(id, cx);
    assert_eq!((own.port, own.user.as_deref()), (Some(3390), Some("admin")));
    fixture.click("prop-password-saved", cx);
    fixture.type_into("prop-password", "hunter2", cx);
    fixture.press("enter", cx);
    let password =
        |cx: &mut TestAppContext| fixture.saved_secret(id, mrx_core::SecretKind::Password, cx);
    assert_eq!(password(cx).as_deref(), Some("hunter2"));
    fixture.click("prop-password-remove", cx);
    fixture.choose("remove-agree", cx);
    assert_eq!(password(cx), None);

    fixture.replace_tree(cx, |tree| with_foreign(tree, id, "VNC", ""));
    let shown = lines(cx);
    assert!(
        shown.iter().any(|line| line == strings::NOTHING_SET),
        "{shown:?}"
    );
}

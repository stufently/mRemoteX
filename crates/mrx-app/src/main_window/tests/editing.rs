//! Changing the tree: names, places, new nodes and those that go.

use super::*;
use mrx_core::NodeKind;

#[gpui_kit::test]
async fn delete_names_what_goes(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    let eu = fixture.folder(Some(prod), "EU", cx);
    fixture.folder(Some(prod), "US", cx);
    for index in 0..14 {
        fixture.server(Some(eu), &format!("web-{index}"), cx);
    }
    let alone = fixture.server(None, "alone", cx);
    fixture.select("Prod", cx);
    fixture.press("delete", cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("Delete \"Prod\"?"), "{texts}");
    assert!(texts.contains("2 folders and 14 servers"), "{texts}");
    // The button that changes nothing has the keyboard.
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx) && fixture.has_row("Prod", cx));
    // The tree has the keyboard again. The second click of a double click does not count.
    fixture.press("delete", cx);
    fixture.click("delete-agree", cx);
    assert!(fixture.has_dialog(cx) && fixture.has_row("Prod", cx));
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx) && fixture.has_row("Prod", cx));
    fixture.press("delete", cx);
    fixture.choose("delete-agree", cx);
    assert_eq!(fixture.rows(cx), ["alone"]);
    assert_eq!(
        fixture.document(cx, |all| all.tree.children(None).to_vec()),
        [alone]
    );

    fixture.choose_in_menu("alone", strings::DELETE, cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("Delete \"alone\"?"), "{texts}");
    assert!(!texts.contains(" servers"), "{texts}");
}

/// Something can change while the question is open.
#[gpui_kit::test]
async fn delete_asks_again_if_there_is_more_now(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    fixture.server(Some(prod), "web-01", cx);
    fixture.select("Prod", cx);
    fixture.press("delete", cx);
    fixture.server(Some(prod), "web-02", cx);
    fixture.choose("delete-agree", cx);
    assert!(fixture.has_dialog(cx) && fixture.has_row("Prod", cx));
    assert!(fixture.texts(cx).contains("2 servers"));
    fixture.choose("delete-agree", cx);
    assert!(fixture.rows(cx).is_empty());
}

#[gpui_kit::test]
async fn renaming_is_done_by_enter_and_dropped_by_escape(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "web-01", cx);
    fixture.select("web-01", cx);
    fixture.press("f2", cx);
    assert_eq!(fixture.value_of("rename", cx), "web-01");
    fixture.window(cx, |window, cx| window.input("web-02", cx));
    fixture.press("escape", cx);
    assert!(!fixture.has("rename", cx));
    assert_eq!(fixture.rows(cx), ["web-01"]);
    fixture.press("f2", cx);
    fixture.window(cx, |window, cx| window.input("web-03", cx));
    // These keys belong to the text now.
    fixture.press("home", cx);
    fixture.press("delete", cx);
    assert!(!fixture.has_dialog(cx));
    fixture.press("enter", cx);
    assert!(!fixture.has("rename", cx));
    assert_eq!(fixture.rows(cx), ["eb-03"]);
    // Enter was not a wish to connect.
    assert_eq!(fixture.main.read_with(cx, |main, _| main.tabs.len()), 0);
    // Nothing is no name.
    fixture.press("f2", cx);
    fixture.press("backspace", cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.rows(cx), ["eb-03"]);
}

#[gpui_kit::test]
async fn new_nodes_go_where_the_selection_is(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.click("add-folder", cx);
    // It has a name already, and can get another one at once.
    fixture.window(cx, |window, cx| window.input("Prod", cx));
    fixture.press("enter", cx);
    assert_eq!(fixture.rows(cx), ["Prod"]);
    fixture.click("add-server", cx);
    // The first field has the keyboard.
    fixture.window(cx, |window, cx| window.input("web-01.example", cx));
    fixture.press("enter", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "web-01.example"]);
    // Next to the selected server, in the same folder.
    fixture.click("add-server", cx);
    fixture.type_into("new-host", "bad host", cx);
    fixture.click("new-server-add", cx);
    assert!(fixture.texts(cx).contains(strings::BAD_HOST));
    fixture.replace_text("new-host", "192.0.2.7", cx);
    fixture.type_into("new-name", "db", cx);
    fixture.click("new-server-add", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.rows(cx), ["Prod", "web-01.example", "db"]);
    let host = fixture.document(cx, |all| {
        let id = all.tree.find("db")[0];
        all.tree.get(id).unwrap().kind.clone()
    });
    assert!(matches!(host, NodeKind::Server { host, .. } if host == "192.0.2.7"));
    fixture.choose_in_menu("Prod", strings::DUPLICATE, cx);
    assert_eq!(fixture.document(cx, |all| all.tree.children(None).len()), 2);
}

/// Enter also asks the dialog to close, before the answer is there.
#[gpui_kit::test]
async fn enter_shows_why_there_is_no_new_server(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.click("add-server", cx);
    for host in ["", "bad host"] {
        fixture.window(cx, |window, cx| window.input(host, cx));
        for field in ["new-host", "new-name"] {
            fixture.click(field, cx);
            fixture.press("enter", cx);
            assert!(fixture.has_dialog(cx), "{host}: {field}");
            let texts = fixture.texts(cx);
            assert!(texts.contains(strings::BAD_HOST), "{texts}");
        }
        fixture.click("new-host", cx);
    }
    fixture.replace_text("new-host", "a.example", cx);
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.rows(cx), ["a.example"]);
}

#[gpui_kit::test]
async fn dragging_moves_a_server(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for name in ["a", "b", "c"] {
        fixture.server(None, name, cx);
    }
    let folder = fixture.folder(None, "Prod", cx);
    let drag = |from: &str, to: &str, part: f32, cx: &mut TestAppContext| {
        let (from, to) = (fixture.row_at(from, 0.5, cx), fixture.row_at(to, part, cx));
        fixture.window(cx, |window, cx| window.drag(from, to, cx));
        fixture.rows(cx)
    };
    assert_eq!(drag("a", "b", 0.8, cx), ["b", "a", "c", "Prod"]);
    assert_eq!(drag("c", "b", 0.2, cx), ["c", "b", "a", "Prod"]);
    assert_eq!(drag("Prod", "c", 0.2, cx), ["Prod", "c", "b", "a"]);
    drag("b", "Prod", 0.5, cx);
    assert_eq!(
        fixture.document(cx, |all| all.tree.children(Some(folder)).len()),
        1
    );
    // A folder does not go into itself, and nobody is told about it.
    fixture.folder(Some(folder), "EU", cx);
    fixture.double_click_row("Prod", cx);
    let rows = fixture.rows(cx);
    assert_eq!(drag("Prod", "EU", 0.5, cx), rows);
}

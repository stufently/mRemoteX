//! The properties under the tree.

use mrx_core::NodeKind;

use super::*;

#[gpui_kit::test]
async fn inherited_field_shows_its_folder(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let folder = fixture.folder(None, "EU", cx);
    fixture.set(folder, cx, |own| own.port = Some(2200));
    let inner = fixture.folder(Some(folder), "web", cx);
    fixture.server(Some(inner), "web-01", cx);
    fixture.select("EU", cx);
    assert_eq!(fixture.value_of("prop-port", cx), "2200");
    fixture.press("enter", cx);
    fixture.double_click_row("web", cx);
    fixture.select("web-01", cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("2200 — from \"EU\""), "{texts}");
    assert!(texts.contains("30 — default"), "{texts}");
    assert!(texts.contains(strings::COMMAND_IS_PLAIN_TEXT), "{texts}");
    assert!(
        !fixture.has("prop-port", cx),
        "there is nothing of its own to edit"
    );
    // A folder has no address.
    fixture.select("EU", cx);
    assert!(!fixture.has("prop-host", cx));
}

#[gpui_kit::test]
async fn clearing_an_own_field_inherits_again(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let folder = fixture.folder(None, "EU", cx);
    fixture.set(folder, cx, |own| own.port = Some(2200));
    let id = fixture.server(Some(folder), "web-01", cx);
    fixture.set(id, cx, |own| own.port = Some(22));
    fixture.double_click_row("EU", cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-port", "", cx);
    // Leaving the field is enough.
    fixture.click("tree-search", cx);
    assert_eq!(fixture.own(id, cx).port, None);
    assert!(fixture.texts(cx).contains("2200 — from \"EU\""));
    // The value of the folder is the first one of its own.
    fixture.click("prop-port-own", cx);
    assert_eq!(fixture.value_of("prop-port", cx), "2200");
    fixture.replace_text("prop-port", "70000", cx);
    fixture.press("enter", cx);
    assert!(fixture.texts(cx).contains(strings::BAD_PORT));
    assert_eq!(fixture.own(id, cx).port, None);
    fixture.replace_text("prop-port", "2022", cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.own(id, cx).port, Some(2022));
    assert!(!fixture.texts(cx).contains(strings::BAD_PORT));
    fixture.click("prop-port-inherit", cx);
    assert_eq!(fixture.own(id, cx).port, None);
}

/// The text belongs to the node for which it was typed.
#[gpui_kit::test]
async fn a_click_on_another_row_keeps_the_edit(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let [a, b] = ["a", "b"].map(|name| fixture.server(None, name, cx));
    fixture.select("a", cx);
    fixture.replace_text("prop-host", "192.0.2.1", cx);
    fixture.select("b", cx);
    let host = |id, cx: &mut TestAppContext| {
        fixture.document(cx, |all| match &all.tree.get(id).unwrap().kind {
            NodeKind::Server { host, .. } => host.clone(),
            NodeKind::Folder | NodeKind::Foreign { .. } => panic!("not a server"),
        })
    };
    assert_eq!(host(a, cx), "192.0.2.1");
    assert_eq!(host(b, cx), "b.example");
    assert_eq!(fixture.value_of("prop-host", cx), "b.example");

    // Another row without a click: the field has not lost the keyboard yet.
    fixture.replace_text("prop-host", "192.0.2.2", cx);
    let properties = |main: &MainWindow| main.stage.properties().unwrap().clone();
    fixture.update(cx, |main, window, cx| {
        properties(main).update(cx, |properties, cx| properties.show(Some(a), window, cx));
    });
    assert_eq!(host(a, cx), "192.0.2.1");
    assert_eq!(host(b, cx), "192.0.2.2");
}

#[gpui_kit::test]
async fn closing_the_window_keeps_the_edit(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let id = fixture.server(None, "a", cx);
    fixture.select("a", cx);
    fixture.replace_text("prop-name", "b", cx);
    assert!(!fixture.close(cx), "it has something to save");
    let name = fixture.document(cx, |all| all.tree.get(id).unwrap().name.clone());
    assert_eq!(name, "b");
    let start = Instant::now();
    while !fixture.is_gone(cx) {
        assert!(start.elapsed() < Duration::from_secs(20), "it stays open");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The user sees why, and has the text to correct it.
#[gpui_kit::test]
async fn a_change_that_fails_keeps_the_window_open(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    fixture.server(None, "a", cx);
    fixture.wait_until_saved(cx);
    fixture.select("a", cx);
    // A secret does not stay.
    fixture.click("prop-password-saved", cx);
    let long = gpui_kit::ClipboardItem::new_string("x".repeat(5000));
    cx.write_to_clipboard(long);
    fixture.click("prop-password", cx);
    fixture.press("ctrl-v", cx);
    assert_eq!(fixture.typed_secrets(cx), 5000);
    assert!(!fixture.close(cx) && !fixture.is_gone(cx));
    assert_eq!(fixture.notices(cx), 1);
    assert_eq!(fixture.typed_secrets(cx), 0);
    for (own, input, text, problem) in [
        (None, "prop-host", "bad host", strings::BAD_HOST),
        (
            Some("prop-port-own"),
            "prop-port",
            "70000",
            strings::BAD_PORT,
        ),
    ] {
        if let Some(own) = own {
            fixture.click(own, cx);
        }
        fixture.replace_text(input, text, cx);
        assert!(!fixture.close(cx) && !fixture.is_gone(cx), "{input}");
        assert!(fixture.texts(cx).contains(problem), "{input}");
        assert_eq!(fixture.value_of(input, cx), text);
        assert_eq!(fixture.notices(cx), 2, "the field can be out of sight");
        fixture.click(input, cx);
        fixture.press("escape", cx);
    }
    assert!(fixture.close(cx), "nothing is left to write");
}

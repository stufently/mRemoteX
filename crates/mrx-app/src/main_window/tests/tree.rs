//! The tree: its rows, its keys and its menu.

use super::*;
use mrx_core::Command;

#[gpui_kit::test]
async fn search_shows_matches_with_their_folders(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    let eu = fixture.folder(Some(prod), "EU", cx);
    fixture.server(Some(eu), "web-01", cx);
    fixture.server(Some(eu), "db-01", cx);
    fixture.folder(None, "Test", cx);
    assert_eq!(
        fixture.rows(cx),
        ["Prod", "Test"],
        "folders are closed at first"
    );
    fixture.type_into("tree-search", "WEB", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "EU", "web-01"]);
    // By the address too.
    fixture.replace_text("tree-search", "db-01.exam", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "EU", "db-01"]);
    // A folder that matches brings what is in it, still closed.
    fixture.replace_text("tree-search", "eu", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "EU"]);
    fixture.double_click_row("EU", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "EU", "web-01", "db-01"]);
    fixture.replace_text("tree-search", "nothing like this", cx);
    assert!(fixture.rows(cx).is_empty());
    assert!(fixture.texts(cx).contains(strings::NOTHING_FOUND));
}

#[gpui_kit::test]
async fn clearing_search_restores_expanded_folders(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    fixture.server(Some(prod), "web-01", cx);
    let test = fixture.folder(None, "Test", cx);
    fixture.server(Some(test), "web-02", cx);
    fixture.double_click_row("Test", cx);
    let before = ["Prod", "Test", "web-02"];
    assert_eq!(fixture.rows(cx), before);
    // Task 14 saves it from there.
    let expanded =
        |cx: &mut TestAppContext| fixture.document(cx, |all| all.session.expanded.clone());
    assert_eq!(expanded(cx), [test]);
    fixture.type_into("tree-search", "web", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "web-01", "Test", "web-02"]);
    fixture.double_click_row("Test", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "web-01", "Test"]);
    assert_eq!(expanded(cx), [test]);
    fixture.click("tree-search", cx);
    fixture.press("escape", cx);
    assert_eq!(fixture.rows(cx), before);
}

#[gpui_kit::test]
async fn delete_belongs_to_the_terminal_there(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.server(None, "web-01", cx);
    fixture.select("web-01", cx);
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    // The terminal has the keyboard, and the row is still selected.
    for key in ["delete", "f2", "enter"] {
        fixture.press(key, cx);
        assert!(
            !fixture.has_dialog(cx) && !fixture.has("rename", cx),
            "{key}"
        );
    }
    assert_eq!(fixture.rows(cx), ["web-01"]);
}

#[gpui_kit::test]
async fn no_key_of_the_tree_works_under_a_question(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.server(None, "web-01", cx);
    fixture.select("web-01", cx);
    let _answer = fixture.ask("SHA256:new", cx);
    for key in ["delete", "f2"] {
        fixture.press(key, cx);
    }
    assert!(!fixture.has("delete-agree", cx) && !fixture.has("rename", cx));
    assert_eq!(fixture.rows(cx), ["web-01"]);
}

#[gpui_kit::test]
async fn a_double_click_fills_the_form(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let folder = fixture.folder(None, "EU", cx);
    fixture.set(folder, cx, |own| {
        (own.port, own.user) = (Some(2200), Some("admin".into()));
    });
    fixture.server(Some(folder), "web-01", cx);
    // Enter opens the folder.
    fixture.select("EU", cx);
    fixture.press("enter", cx);
    fixture.double_click_row("web-01", cx);
    let values = ["host", "port", "user", "key"].map(|id| fixture.value_of(id, cx));
    assert_eq!(values, ["web-01.example", "2200", "admin", ""]);
    assert!(fixture.main.read_with(cx, |main, _| main.tabs.len() == 0));
}

#[gpui_kit::test]
async fn replace_key_reaches_the_changed_key(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.server(None, "web-01", cx);
    let host = "127.0.0.1".to_owned();
    fixture.run(Command::SetHost { id, host }, cx);
    fixture.set(id, cx, |own| own.port = Some(port));
    fixture.choose_in_menu("web-01", strings::REPLACE_KEY_COMMAND, cx);
    // The program knows of no other key yet and says what to do.
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.notices(cx), 1);
    // It lies over the button.
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
    fixture.fill_form(port, cx);
    fixture.click("connect", cx);
    let changed = SshError::HostKeyChanged {
        old: "SHA256:old".into(),
        new: "SHA256:new".into(),
    };
    fixture.update(cx, |main, window, cx| {
        let tab = main.tabs.active_tab().unwrap().id;
        main.on_session_event(tab, Some(SessionEvent::Failed(changed)), window, cx);
    });
    fixture.frame(cx);
    fixture.press("escape", cx);
    fixture.choose_in_menu("web-01", strings::REPLACE_KEY_COMMAND, cx);
    assert!(fixture.has("key-replace", cx));
}

#[gpui_kit::test]
async fn a_name_from_a_file_hides_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.folder(None, "a\u{202e}b", cx);
    assert_eq!(fixture.rows(cx), ["a\u{fffd}b"]);
    fixture.select("a\u{fffd}b", cx);
    fixture.press("delete", cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("Delete \"a\u{fffd}b\"?"), "{texts}");
    assert!(!texts.contains('\u{202e}'), "{texts}");
}

/// The time is printed; the limit is far above it, for a busy computer.
#[gpui_kit::test]
async fn two_thousand_servers_are_no_burden(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| {
        for folder in 0..40 {
            let name = format!("folder-{folder}");
            let add = Command::AddFolder { parent: None, name };
            let parent = workspace.document.apply(add, mrx_core::LoginChange::Allow);
            let parent = parent.unwrap();
            for server in 0..50 {
                let name = format!("web-{folder}-{server}");
                let host = format!("{name}.example");
                let add = Command::AddServer { parent, name, host };
                let added = workspace.document.apply(add, mrx_core::LoginChange::Allow);
                added.unwrap();
            }
        }
        let folders = workspace.document.tree.children(None).to_vec();
        workspace.set_expanded(folders, cx);
    });
    let measure = |what: &str, cx: &mut TestAppContext, act: &dyn Fn(&mut TestAppContext)| {
        let start = Instant::now();
        act(cx);
        fixture.frame(cx);
        let time = start.elapsed();
        println!("{what}: {time:?}");
        assert!(time < Duration::from_secs(2), "{what}: {time:?}");
    };
    measure("first frame", cx, &|_| {});
    measure("another frame", cx, &|_| {});
    fixture.select("folder-0", cx);
    measure("next row", cx, &|cx| fixture.press("down", cx));
    measure("last row", cx, &|cx| {
        fixture.press("up", cx);
        fixture.press("up", cx);
    });
    assert!(fixture.has_row("web-39-49", cx));
    measure("search", cx, &|cx| {
        fixture.type_into("tree-search", "39-49", cx)
    });
    assert_eq!(fixture.rows(cx), ["folder-39", "web-39-49"]);
    measure("one letter", cx, &|cx| {
        fixture.replace_text("tree-search", "w", cx)
    });
}

//! The window without a mouse and without a screen, and as one of the windows of the program.

use gpui_kit::Role;
use gpui_kit::test::TestQueryExt as _;

use super::*;

fn focused(fixture: &Fixture, cx: &mut TestAppContext) -> String {
    fixture.frame(cx);
    fixture.window(cx, |window, _| {
        let elements = window.elements();
        let mut found = elements.iter().filter(|it| it.focused() == Some(true));
        let name = found.next_back().and_then(|it| it.label());
        name.unwrap_or_default().to_owned()
    })
}

#[gpui_kit::test]
async fn everything_can_be_reached_and_has_a_name(cx: &mut TestAppContext) {
    let command = node("run", "SSH2", "192.0.2.40", "OpeningCommand=\"uptime\"");
    let xml = with_nodes(&command);
    let fixture = Fixture::importing(&xml, cx).await;
    fixture.click("import-file", cx);
    let expected = [
        strings::BROWSE,
        strings::IMPORT_REPORT,
        strings::IMPORT_PASSWORDS,
        strings::IMPORT_COMMANDS,
        strings::COMMANDS_IN_FILE,
        strings::CANCEL,
        strings::IMPORT,
    ];
    for name in expected {
        fixture.press("tab", cx);
        assert_eq!(focused(&fixture, cx), name);
    }
    let read = fixture.read_aloud(cx);
    for name in [
        strings::IMPORT_FILE,
        strings::IMPORT_REPORT,
        strings::COMMANDS_IN_FILE,
        "Will be added: 1 folder, 3 servers",
        "run: uptime",
    ] {
        assert!(read.contains(name), "{name}\n\n{read}");
    }
}

#[gpui_kit::test]
async fn enter_on_a_box_imports(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.click("import-file", cx);
    for _ in 0..3 {
        fixture.press("tab", cx);
    }
    fixture.press("enter", cx);
    assert!(fixture.tree(cx) == Tree::default(), "too fast");
    let_time_pass();
    fixture.press("enter", cx);
    fixture.wait_for_import(cx);
    assert_eq!(fixture.tree(cx).find("web-01").len(), 1);
}

#[gpui_kit::test]
async fn the_menu_shows_the_window_that_is_open(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    use_computer(fixture.dir.path(), cx);
    fixture.click("tree-menu", cx);
    fixture.choose_item(strings::IMPORT_FROM_MREMOTENG, cx);
    fixture.wait_for_import(cx);
    let first = fixture.import_window(cx);
    let dialogs = |cx: &mut TestAppContext| {
        fixture.frame(cx);
        fixture.window(cx, |window, _| window.find_all_by_role(Role::Dialog).len())
    };
    assert_eq!(dialogs(cx), 1);
    fixture.open_import(OriginSource::SshConfig, cx);
    assert_eq!(dialogs(cx), 1);
    assert!(fixture.import_window(cx) == first);
    // The program does not close over it.
    assert!(!fixture.close(cx));
    fixture.shows(&[strings::import_title(OriginSource::MremoteNg)], cx);
    fixture.press("escape", cx);
    assert!(fixture.close(cx));
    drop(first);

    fixture.click("tree-menu", cx);
    fixture.choose_item(strings::IMPORT_FROM_SSH_CONFIG, cx);
    fixture.shows(&[strings::import_title(OriginSource::SshConfig)], cx);
}

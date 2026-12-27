//! The button Import: everything on the screen comes into the tree, and nothing else does.

use mrx_core::NodeKind;

use super::*;

/// The command of each server, by its name.
fn commands(fixture: &Fixture, cx: &mut TestAppContext) -> Vec<Option<String>> {
    let tree = fixture.tree(cx);
    let of = |name: &str| {
        tree.get(tree.find(name)[0])
            .unwrap()
            .own
            .login_command
            .clone()
    };
    vec![of("run-1"), of("run-2")]
}

#[gpui_kit::test]
async fn commands_are_shown_whole_and_come_only_with_the_box(cx: &mut TestAppContext) {
    let long = format!("sudo -i {}end", "x".repeat(900));
    let nodes = [
        node("run-1", "SSH2", "192.0.2.40", "OpeningCommand=\"uptime\""),
        node(
            "run-2",
            "SSH2",
            "192.0.2.41",
            &format!("OpeningCommand=\"{long}\""),
        ),
    ];
    let xml = with_nodes(&nodes.concat());
    for wanted in [false, true] {
        let fixture = Fixture::importing(&xml, cx).await;
        let second = format!("run-2: {long}");
        fixture.shows(&[strings::IMPORT_COMMANDS, "run-1: uptime", &second], cx);
        assert!(
            !fixture.has_tick("import-commands", cx),
            "it is off at first"
        );
        if wanted {
            fixture.click("import-commands", cx);
        }
        fixture.choose("import-submit", cx);
        fixture.wait_for_import(cx);
        let expected = [Some("uptime".to_owned()), Some(long.clone())];
        let expected = expected.map(|command| command.filter(|_| wanted));
        assert_eq!(commands(&fixture, cx), expected);
    }

    // The agreement was about the commands of this file and not of the next one.
    let fixture = Fixture::importing(&xml, cx).await;
    let boxes = ["import-commands", "import-passwords"];
    for id in boxes {
        fixture.click(id, cx);
        fixture.wait_for_import(cx);
        assert!(fixture.has_tick(id, cx), "{id}");
    }
    let next = xml.replace("uptime", "reboot");
    fixture.name_file(&fixture.file("next.xml", &next), cx);
    fixture.shows(&["run-1: reboot"], cx);
    for id in boxes {
        assert!(!fixture.has_tick(id, cx), "{id}: nobody has agreed to this");
    }
}

/// Another tab can change the tree while somebody reads the numbers.
#[gpui_kit::test]
async fn other_numbers_are_shown_before_anything_comes(cx: &mut TestAppContext) {
    let extra = node("late", "SSH2", "192.0.2.40", "");
    let fixture = Fixture::importing(&with_nodes(&extra), cx).await;
    fixture.shows(&["Will be added: 1 folder, 3 servers"], cx);
    let file = mrx_import::ConfCons::open(STANDARD.as_bytes()).unwrap();
    let import = file.contents(None).unwrap().import;
    let command = mrx_core::Command::Import {
        import: import.into(),
        options: mrx_core::ImportOptions {
            commands: false,
            fill_passwords: false,
        },
    };
    fixture.run(command, cx);
    let before = fixture.tree(cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    assert!(fixture.tree(cx) == before);
    let expected = [
        strings::TREE_HAS_CHANGED,
        "Will be added: 0 folders, 1 server",
        "Already here: 4 (not changed)",
    ];
    fixture.shows(&expected, cx);
    // The second click of a double click is not about the new numbers.
    fixture.click("import-submit", cx);
    assert!(fixture.tree(cx) == before);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["Added: 0 folders, 1 server"], cx);
    fixture.does_not_show(&[strings::TREE_HAS_CHANGED], cx);
    assert_eq!(fixture.tree(cx).find("late").len(), 1);
}

#[gpui_kit::test]
async fn an_import_keeps_what_was_there(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let own = fixture.server(None, "own", cx);
    fixture.import(STANDARD, cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    let tree = fixture.tree(cx);
    assert!(tree.get(own).is_some());
    let prod = tree.get(tree.find("Prod")[0]).unwrap();
    assert!(prod.kind == NodeKind::Folder);
    assert_eq!(
        tree.get(tree.find("web-01")[0]).unwrap().parent,
        Some(prod.id)
    );
    fixture.wait_until_saved(cx);
}

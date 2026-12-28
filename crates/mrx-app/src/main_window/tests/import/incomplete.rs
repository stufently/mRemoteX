//! Servers that do not come as somebody could think: without a user, or without their command.

use super::*;

const NO_USER: &str = "1 server comes without a user. To connect, set one in the properties of \
    the server or its folder.";
const COMMANDS_STAY: &str = "An import does not add or change the commands of servers and folders \
    that are already here.";

#[gpui_kit::test]
async fn a_server_without_a_user_is_named(cx: &mut TestAppContext) {
    let nobody = |name, protocol| {
        let node = node(name, protocol, "192.0.2.40", "");
        node.replace("\"tester\"", "\"\"")
    };
    let nodes = [nobody("lonely", "SSH2"), nobody("screen", "VNC")];
    let fixture = Fixture::importing(&with_nodes(&nodes.concat()), cx).await;
    fixture.shows(&[NO_USER, "lonely"], cx);
    fixture.does_not_show(&["screen"], cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["Added: 1 folder, 3 servers", NO_USER], cx);
}

/// Usually it is the one of this computer.
#[gpui_kit::test]
async fn a_name_in_the_ssh_config_without_a_user_is_named(cx: &mut TestAppContext) {
    let config = "Host lonely\nHostName 192.0.2.10\nHost web-01\nUser admin\n";
    for (user, is_named) in [("tester", false), ("", true)] {
        let fixture = Fixture::new(cx).await;
        fixture.make_tall(cx);
        use_computer(fixture.dir.path(), cx);
        cx.update_global::<Computer, _>(|computer, _| {
            computer.env.insert("USERNAME".to_owned(), user.to_owned());
        });
        let path = fixture.file("config", config);
        fixture.open_import(OriginSource::SshConfig, cx);
        fixture.wait_for_import(cx);
        fixture.name_file(&path, cx);
        fixture.shows(&["Will be added: 1 folder, 2 servers"], cx);
        let texts = fixture.texts(cx);
        assert_eq!(texts.contains(NO_USER), is_named, "{texts}");
        assert_eq!(texts.contains("lonely"), is_named, "{texts}");
    }
}

#[gpui_kit::test]
async fn commands_of_known_servers_are_not_offered(cx: &mut TestAppContext) {
    let run = |name, command: &str| {
        let command = format!("OpeningCommand=\"{command}\"");
        node(name, "SSH2", "192.0.2.40", &command)
    };
    let known = run("run-1", "uptime");
    let fixture = Fixture::importing(&with_nodes(&known), cx).await;
    assert!(fixture.has("import-commands", cx));
    fixture.does_not_show(&[COMMANDS_STAY], cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.choose("import-close", cx);

    fixture.import(&with_nodes(&known), cx);
    fixture.shows(&[COMMANDS_STAY], cx);
    for id in ["import-commands", "import-command-list"] {
        assert!(!fixture.has(id, cx), "{id}");
    }
    // With a new one there is something to choose, but still not for the first.
    let both = format!("{known}{}", run("run-2", "reboot"));
    fixture.name_file(&fixture.file("both.xml", &with_nodes(&both)), cx);
    fixture.shows(&[COMMANDS_STAY, "run-2: reboot"], cx);
    fixture.click("import-commands", cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    let tree = fixture.tree(cx);
    let command = |name: &str| {
        let node = tree.get(tree.find(name)[0]).unwrap();
        node.own.login_command.clone()
    };
    assert_eq!(command("run-1"), None);
    assert_eq!(command("run-2").as_deref(), Some("reboot"));
}

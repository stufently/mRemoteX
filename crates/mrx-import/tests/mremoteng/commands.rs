//! Commands that run after the login.

use crate::check::{contents, login, node, read};
use crate::login::text;
use crate::sample::{Item, folder, ssh, xml_of};

fn command(item: Item, text: &str) -> Item {
    item.with("OpeningCommand", text)
}

#[test]
fn command_is_as_the_user() {
    let quiet = folder("Quiet", vec![ssh("d").heir()]);
    let servers = vec![
        command(ssh("a"), "sudo -i"),
        ssh("b").heir(),
        ssh("c"),
        quiet,
    ];
    let items = [command(folder("A", servers), "uptime")];
    for (name, command) in [("a", "sudo -i"), ("b", "uptime"), ("c", ""), ("d", "")] {
        assert_eq!(login(&items, name).2, command);
    }
    let list = contents(&items);
    for (name, command) in [
        ("A", text("uptime")),
        ("a", text("sudo -i")),
        ("b", None),
        ("c", text("")),
        ("Quiet", text("")),
        ("d", None),
    ] {
        assert!(node(&list, name).own.login_command == command, "{name}");
    }
    assert!(
        node(&contents(&[ssh("c")]), "c")
            .own
            .login_command
            .is_none()
    );
}

#[test]
fn command_came_with_format_2_7() {
    let items = [command(ssh("web"), "sudo -i")];
    for (version, expected) in [
        ("2.6", None),
        ("2.7", text("sudo -i")),
        ("2.10", text("sudo -i")),
    ] {
        let list = read(&xml_of(version, &items));
        assert!(node(&list, "web").own.login_command == expected);
    }
}

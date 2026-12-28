//! What the plan says about a server that cannot be used right away, or not as in the file.

use mrx_core::{Document, Expect, ImportNode};

use crate::common::set_props;
use crate::file::{COMMANDS, PLAIN, dir, expected, import, list, origin, prod, rdp, web};
use crate::logins::{later, user};
use crate::look::id;

/// Its user is the one of its folder, whoever that is.
fn from_folder(key: &str, parent: Option<&str>) -> ImportNode {
    let mut node = web(key, parent);
    node.own.user = None;
    expected(&mut node).user = Expect::FromFolder;
    node
}

/// Without a user, whatever the folder says.
fn nobody(key: &str, parent: Option<&str>) -> ImportNode {
    let mut node = web(key, parent);
    node.own.user = user("");
    expected(&mut node).user = Expect::Exactly(None);
    node
}

#[test]
fn new_servers_without_a_user_are_named() {
    let nodes = || {
        vec![
            prod(None),
            dir("free", None),
            web("root", None),
            from_folder("heir", Some("prod")),
            nobody("nobody", Some("prod")),
            from_folder("lost", Some("free")),
            from_folder("top", None),
            rdp(from_folder("win", None)),
        ]
    };
    let mut doc = Document::default();
    let plan = import(&mut doc, PLAIN, list(nodes()));
    assert!(plan.no_user == ["nobody", "lost", "top"].map(origin));
    let plan = import(&mut doc, PLAIN, list(nodes()));
    assert!(plan.no_user.is_empty(), "they are not new any more");
}

/// The folder in the tree counts, not the one in the file.
#[test]
fn user_of_the_folder_can_be_gone() {
    let no_user = |doc: &mut Document| {
        let prod = id(doc, "prod");
        set_props(doc, prod, |own| own.user = None);
    };
    let new = from_folder("new", Some("prod"));
    let (_, plan) = later(|| prod(None), no_user, new, PLAIN);
    assert!(plan.no_user == [origin("new")]);
}

fn with_command(mut node: ImportNode) -> ImportNode {
    let command = Some("uptime".to_owned());
    if let Some(expects) = &mut node.expects {
        expects.command.clone_from(&command);
    }
    node.own.login_command = command;
    node
}

#[test]
fn commands_of_new_and_known_nodes_are_counted_apart() {
    let folder = || with_command(prod(None));
    let heir = |key: &str| {
        let mut node = with_command(web(key, Some("prod")));
        node.own.login_command = None;
        node
    };
    for options in [PLAIN, COMMANDS] {
        let mut doc = Document::default();
        let count = |doc: &mut Document, nodes| {
            let plan = import(doc, options, list(nodes));
            (plan.commands, plan.known_commands)
        };
        let first = vec![folder(), heir("one"), web("plain", None)];
        assert_eq!(count(&mut doc, first), (2, 0));
        let same = vec![folder(), heir("one"), web("plain", None)];
        assert_eq!(count(&mut doc, same), (0, 2));
        // It gets the command of the file, although the folder is not new.
        let more = vec![folder(), heir("one"), heir("two")];
        assert_eq!(count(&mut doc, more), (1, 2));
        let foreign = rdp(with_command(web("win", None)));
        assert_eq!(count(&mut doc, vec![foreign]), (0, 0));
    }
}

//! `own` and `expects` of a node must tell the same story.

use mrx_core::{CommandError, Document, Expect, ExpectedPassword, ImportNode, SecretSource};

use crate::file::{PLAIN, dir, expected, heir, import, list, origin, prod, rdp, web, web_with};
use crate::look::password;
use crate::refuse::{refuse, with};

#[test]
fn own_settings_say_the_same_as_the_login() {
    let changes: [fn(&mut ImportNode); 10] = [
        |node| node.own.port = Some(2222),
        |node| node.own.user = Some("admin".to_owned()),
        |node| node.own.user = Some(String::new()),
        |node| expected(node).user = Expect::FromFolder,
        |node| expected(node).user = Expect::Exactly(None),
        |node| node.own.login_command = Some("sudo -i".to_owned()),
        |node| {
            node.own.login_command = Some(String::new());
            expected(node).command = Some("sudo -i".to_owned());
        },
        |node| {
            node.own.login_command = Some("reboot".to_owned());
            expected(node).command = Some("sudo -i".to_owned());
        },
        |node| expected(node).password = ExpectedPassword::Folder(origin("prod")),
        |node| {
            node.own.port = None;
            expected(node).port = Expect::FromFolder;
        },
    ];
    for (number, change) in changes.into_iter().enumerate() {
        for kind in [|node| node, rdp] {
            let node = with(kind(web("a", Some("prod"))), change);
            let error = refuse(&mut Document::default(), vec![prod(Some("one")), node]);
            assert_eq!(error, CommandError::BadImport, "case {number}");
        }
    }
}

/// Somebody can change the user of a folder in between: the password would go out under
/// that name.
#[test]
fn password_of_a_folder_needs_the_user_of_the_file() {
    for kind in [|node| node, rdp] {
        let node = with(kind(heir("a", "prod")), |node| {
            expected(node).user = Expect::FromFolder;
        });
        let error = refuse(&mut Document::default(), vec![prod(Some("one")), node]);
        assert_eq!(error, CommandError::BadImport);
    }
    // The own password of a server, too.
    let own = with(web_with("a", None, "one"), |node| {
        node.own.user = None;
        expected(node).user = Expect::FromFolder;
    });
    let error = refuse(&mut Document::default(), vec![own]);
    assert_eq!(error, CommandError::BadImport);
}

#[test]
fn an_empty_text_is_the_same_as_none() {
    let node = with(web("a", None), |node| {
        node.own.user = Some(String::new());
        node.own.login_command = Some(String::new());
        expected(node).user = Expect::Exactly(None);
    });
    // Not read yet: it asks, and the value can still come.
    let unread = with(web_with("b", None, "one"), |node| {
        node.password = None;
        node.own.password = Some(SecretSource::Ask);
    });
    let read = with(web_with("c", None, "one"), |node| {
        node.own.password = Some(SecretSource::Ask);
    });
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![node, unread, read]));
    assert_eq!(password(&doc, "b"), None);
    assert_eq!(password(&doc, "c"), Some("one"));
}

#[test]
fn password_comes_only_from_a_folder_above() {
    // The branches stand mixed in the list.
    let folders = || {
        vec![
            prod(Some("one")),
            dir("side", None),
            dir("deep", Some("prod")),
            dir("inner", Some("side")),
        ]
    };
    for (parent, is_above) in [
        ("side", false),
        ("inner", false),
        ("prod", true),
        ("deep", true),
    ] {
        for kind in [|node| node, rdp] {
            let mut nodes = folders();
            nodes.push(kind(heir("a", parent)));
            let mut doc = Document::default();
            if is_above {
                import(&mut doc, PLAIN, list(nodes));
                assert_eq!(password(&doc, "a"), Some("one"));
            } else {
                assert_eq!(refuse(&mut doc, nodes), CommandError::BadImport);
            }
        }
    }
    // Nor from one next to it.
    let top = with(heir("a", "prod"), |node| node.parent = None);
    let error = refuse(&mut Document::default(), vec![prod(None), top]);
    assert_eq!(error, CommandError::BadImport);
}

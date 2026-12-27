//! The password of a new folder comes only together with its user. Otherwise a server that
//! somebody makes in the folder later would log in as one user with the password of another.

use mrx_core::{
    CommandError, Document, Expect, ExpectedPassword, ImportNode, MAX_IMPORT_TEXT_BYTES,
    MAX_IMPORT_VALUE_BYTES, Secret, SecretSource,
};

use crate::common::{server, set_props, text};
use crate::file::{FILL, PLAIN, dir, expected, heir, import, list, origin, prod};
use crate::look::{id, login, own};
use crate::refuse::{refuse, with};

struct Case {
    name: &'static str,
    /// Of `prod` in the file.
    user: Option<&'static str>,
    /// Somebody gives `prod` another user before the second import.
    is_changed: bool,
    folder: fn() -> ImportNode,
    /// What the new folder says itself.
    own_user: Option<&'static str>,
    /// Of a server that somebody makes in it.
    mine: (Option<&'static str>, Option<&'static str>),
    /// The server of the file asks, because the user of its folder is another one.
    is_foreign: bool,
}

/// Has a password in the file. Its user comes from `prod`.
fn with_password() -> ImportNode {
    with(dir("eu", Some("prod")), |node| {
        node.password = Some("two".into());
    })
}

fn without_the_option() -> ImportNode {
    with(dir("eu", Some("prod")), |node| {
        node.own.password = Some(SecretSource::Ask);
    })
}

const CASES: [Case; 5] = [
    Case {
        name: "the same user",
        user: Some("admin"),
        is_changed: false,
        folder: with_password,
        own_user: None,
        mine: (Some("admin"), Some("two")),
        is_foreign: false,
    },
    Case {
        name: "another user",
        user: Some("admin"),
        is_changed: true,
        folder: with_password,
        own_user: Some("admin"),
        mine: (Some("admin"), Some("two")),
        is_foreign: false,
    },
    Case {
        name: "no user in the file",
        user: None,
        is_changed: true,
        folder: with_password,
        own_user: Some(""),
        mine: (None, Some("two")),
        is_foreign: false,
    },
    Case {
        name: "a folder without a password",
        user: Some("admin"),
        is_changed: true,
        folder: || dir("eu", Some("prod")),
        own_user: None,
        mine: (Some("somebody"), None),
        is_foreign: false,
    },
    Case {
        name: "without the passwords of the file",
        user: Some("admin"),
        is_changed: true,
        folder: without_the_option,
        own_user: None,
        mine: (Some("somebody"), None),
        is_foreign: true,
    },
];

#[test]
fn password_of_a_new_folder_stays_with_its_user() {
    for options in [PLAIN, FILL] {
        for case in CASES {
            let name = case.name;
            let user = case.user.map(str::to_owned);
            let folder = || with(prod(None), |node| node.own.user = user.clone());
            let eu = (case.folder)();
            let from_eu = eu.password.is_some() || eu.own.password.is_some();
            let new = with(heir("new", "eu"), |node| {
                expected(node).user = Expect::Exactly(user.clone());
                expected(node).password = if from_eu {
                    ExpectedPassword::Folder(origin("eu"))
                } else {
                    ExpectedPassword::Ask
                };
            });

            let mut doc = Document::default();
            import(&mut doc, options, list(vec![folder()]));
            if case.is_changed {
                let prod = id(&doc, "prod");
                set_props(&mut doc, prod, |own| own.user = Some("somebody".to_owned()));
            }
            let plan = import(&mut doc, options, list(vec![folder(), eu, new]));

            assert_eq!(own(&doc, "eu").user.as_deref(), case.own_user, "{name}");
            let eu = id(&doc, "eu");
            let mine = server(&mut doc, Some(eu), "mine");
            let mine = doc.tree.resolve(mine).unwrap();
            let password = match mine.password.value {
                Secret::Saved(id) => text(&doc, id),
                Secret::Ask => None,
            };
            assert_eq!((mine.user.value.as_deref(), password), case.mine, "{name}");
            // The one of the file has the login of the file, and the password if it came.
            assert_eq!(login(&doc, "new"), (2222, user, case.mine.1), "{name}");
            let foreign = [origin("new")];
            let foreign = if case.is_foreign { &foreign[..] } else { &[] };
            assert!(plan.foreign_password == foreign, "{name}");
        }
    }
}

/// It can end up in each of them.
#[test]
fn a_user_that_many_folders_inherit_counts_for_each() {
    let folders = |count: usize, password: Option<&str>| {
        let mut nodes = vec![with(prod(None), |node| {
            node.own.user = Some("x".repeat(MAX_IMPORT_VALUE_BYTES));
        })];
        nodes.extend((0..count).map(|number| {
            with(dir(&number.to_string(), Some("prod")), |node| {
                node.password = password.map(Into::into);
            })
        }));
        nodes
    };
    let count = MAX_IMPORT_TEXT_BYTES / MAX_IMPORT_VALUE_BYTES;
    let fits = [folders(count, None), folders(count / 2, Some("one"))];
    for nodes in fits {
        import(&mut Document::default(), PLAIN, list(nodes));
    }
    let error = refuse(&mut Document::default(), folders(count, Some("one")));
    assert_eq!(error, CommandError::BadImport);
}

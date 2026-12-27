//! The password of a folder is for the user of that folder, whoever logs in with it.

use mrx_core::{Document, Expect, ExpectedPassword, ImportNode, SecretSource};

use crate::common::{save_password, set_props};
use crate::file::{PLAIN, dir, expected, heir, import, list, origin, prod, rdp};
use crate::logins::{later, user};
use crate::look::{id, login, own};

fn change_user(doc: &mut Document) {
    let prod = id(doc, "prod");
    set_props(doc, prod, |own| own.user = user("somebody"));
}

fn change_both(doc: &mut Document) {
    change_user(doc);
    let prod = id(doc, "prod");
    save_password(doc, prod, "of somebody");
}

#[test]
fn password_of_another_user_stays_away() {
    let (doc, plan) = later(
        || prod(Some("one")),
        change_both,
        heir("new", "prod"),
        PLAIN,
    );
    assert_eq!(login(&doc, "new"), (2222, user("admin"), None));
    assert_eq!(own(&doc, "new").password, Some(SecretSource::Ask));
    assert!(plan.foreign_password == [origin("new")]);
}

#[test]
fn password_that_the_folder_gets_later_stays_away_too() {
    let (mut doc, plan) = later(|| prod(None), change_user, heir("new", "prod"), PLAIN);
    assert!(plan.foreign_password == [origin("new")]);
    let prod = id(&doc, "prod");
    save_password(&mut doc, prod, "of somebody");
    assert_eq!(login(&doc, "new"), (2222, user("admin"), None));
}

/// Takes only the password from the folder.
fn root(key: &str, parent: &str) -> ImportNode {
    let mut node = heir(key, parent);
    node.own.user = user("root");
    expected(&mut node).user = Expect::Exactly(user("root"));
    node
}

#[test]
fn own_user_of_the_file_does_not_get_it_either() {
    let same_name = || {
        let mut node = heir("new", "prod");
        node.own.user = user("admin");
        node
    };
    for new in [same_name(), root("new", "prod"), rdp(root("new", "prod"))] {
        let name = new.own.user.clone();
        let (doc, plan) = later(|| prod(Some("one")), change_both, new, PLAIN);
        assert_eq!(login(&doc, "new"), (2222, name, None));
        assert!(plan.foreign_password == [origin("new")]);
    }
}

/// `eu` has the password, and its user comes from `prod`.
fn nested() -> Vec<ImportNode> {
    let mut eu = prod(Some("two"));
    eu.origin = origin("eu");
    eu.parent = Some(origin("prod"));
    eu.own.user = None;
    vec![prod(Some("one")), eu]
}

fn of_eu(mut node: ImportNode) -> ImportNode {
    expected(&mut node).password = ExpectedPassword::Folder(origin("eu"));
    node
}

#[test]
fn user_of_the_folder_can_come_from_above() {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(nested()));
    change_user(&mut doc);
    let mut nodes = nested();
    nodes.push(of_eu(root("new", "eu")));
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert_eq!(login(&doc, "new"), (2222, user("root"), None));
    assert!(plan.foreign_password == [origin("new")]);
}

#[test]
fn user_in_between_changes_nothing_for_the_folder_above() {
    let nodes = || vec![prod(Some("one")), dir("eu", Some("prod"))];
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(nodes()));
    let eu = id(&doc, "eu");
    set_props(&mut doc, eu, |own| own.user = user("somebody"));
    let mut nodes = nodes();
    nodes.push(heir("new", "eu"));
    let plan = import(&mut doc, PLAIN, list(nodes));
    // The user and the password still belong together.
    assert_eq!(login(&doc, "new"), (2222, user("admin"), Some("one")));
    assert!(plan.foreign_password.is_empty());
}

#[test]
fn without_a_change_nobody_asks() {
    let nobody = || {
        let mut folder = prod(Some("three"));
        folder.origin = origin("nobody");
        folder.own.user = user("");
        folder
    };
    let of_nobody = |key: &str| {
        let mut node = root(key, "nobody");
        expected(&mut node).password = ExpectedPassword::Folder(origin("nobody"));
        node
    };
    let mut doc = Document::default();
    for round in ["first", "second"] {
        let key = |name: &str| format!("{name}-{round}");
        let mut nodes = nested();
        nodes.push(nobody());
        nodes.extend([
            heir(&key("heir"), "prod"),
            root(&key("root"), "prod"),
            of_eu(heir(&key("heir-eu"), "eu")),
            of_eu(root(&key("root-eu"), "eu")),
            of_nobody(&key("nobody")),
        ]);
        let plan = import(&mut doc, PLAIN, list(nodes));
        assert!(plan.foreign_password.is_empty());
        for (name, who, value) in [
            ("heir", "admin", "one"),
            ("root", "root", "one"),
            ("heir-eu", "admin", "two"),
            ("root-eu", "root", "two"),
            ("nobody", "root", "three"),
        ] {
            assert_eq!(login(&doc, &key(name)), (2222, user(who), Some(value)));
            assert!(own(&doc, &key(name)).password.is_none());
        }
    }
}
